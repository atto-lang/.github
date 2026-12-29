//! CLI entrypoint for `atto-proj-sync`.

use atto_proj_sync::{
    classify_issue_status, classify_pr_status, extract_issue_refs, is_draft_title, is_ready_issue,
    parse_args, project_repo_map, CommandAction, STATUS_BACKLOG, STATUS_DONE, STATUS_IN_PROGRESS,
    STATUS_IN_REVIEW, STATUS_READY,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

fn print_usage() {
    eprintln!(
        "Usage: atto-proj-sync <collect-repos|setup-boards|dry-run|sync|verify> [--state-file PATH] [--verify-out PATH]"
    );
}

fn run_gh(token: Option<&str>, args: &[&str]) -> Result<Value, String> {
    let mut cmd = Command::new("gh");
    cmd.args(args);
    if let Some(t) = token {
        cmd.env("GH_TOKEN", t);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("failed to spawn gh: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !output.status.success() {
        return Err(format!("gh exit {}: {} {}", output.status, stderr, stdout));
    }
    serde_json::from_str(&stdout).map_err(|e| {
        format!(
            "json parse error: {e}; body={}",
            stdout.chars().take(300).collect::<String>()
        )
    })
}

fn gql_with_retry(
    token: Option<&str>,
    query: &str,
    vars: &[(&str, &str)],
) -> Result<Value, String> {
    let mut attempt = 0u64;
    loop {
        attempt += 1;
        let q_arg = format!("query={query}");
        let mut owned_pairs: Vec<String> = Vec::with_capacity(vars.len());
        for (k, v) in vars {
            owned_pairs.push(format!("{k}={v}"));
        }
        let mut args = vec!["api", "graphql", "-f", &q_arg];
        for p in &owned_pairs {
            args.push("-f");
            args.push(p);
        }
        match run_gh(token, &args) {
            Ok(val) => {
                if let Some(errs) = val.get("errors") {
                    let s = errs.to_string();
                    if (s.contains("rate limit")
                        || s.contains("abuse")
                        || s.contains("timeout")
                        || s.contains("Something went wrong"))
                        && attempt < 4
                    {
                        thread::sleep(Duration::from_secs(3 * attempt));
                        continue;
                    }
                    if val.get("data").is_some() && !val["data"].is_null() {
                        eprintln!(
                            "WARN graphql partial errors: {}",
                            s.chars().take(250).collect::<String>()
                        );
                        return Ok(val);
                    }
                    return Err(format!("graphql errors: {s}"));
                }
                return Ok(val);
            }
            Err(e) => {
                if attempt < 4
                    && (e.contains("502")
                        || e.contains("503")
                        || e.contains("timeout")
                        || e.contains("rate"))
                {
                    thread::sleep(Duration::from_secs(3 * attempt));
                    continue;
                }
                return Err(e);
            }
        }
    }
}

fn gql_data(token: Option<&str>, query: &str, vars: &[(&str, &str)]) -> Result<Value, String> {
    let val = gql_with_retry(token, query, vars)?;
    Ok(val.get("data").cloned().unwrap_or(Value::Null))
}

fn collect_repo_state(read_token: Option<&str>, out_path: &str) -> Result<(), String> {
    let map = project_repo_map();
    let mut all_repos: BTreeSet<String> = BTreeSet::new();
    for repos in map.values() {
        for r in repos {
            all_repos.insert((*r).to_string());
        }
    }
    let repo_list: Vec<String> = all_repos.into_iter().collect();
    let queue = Arc::new(Mutex::new(repo_list));
    let results: Arc<Mutex<BTreeMap<String, Value>>> = Arc::new(Mutex::new(BTreeMap::new()));
    let owned_token = read_token.map(|s| s.to_string());

    let mut handles = Vec::new();
    for _ in 0..8 {
        let queue = Arc::clone(&queue);
        let results = Arc::clone(&results);
        let tok = owned_token.clone();
        handles.push(thread::spawn(move || loop {
            let repo = {
                let mut q = queue.lock().unwrap();
                if q.is_empty() {
                    break;
                }
                q.remove(0)
            };
            let parts: Vec<&str> = repo.split('/').collect();
            let (owner, name) = (parts[0], parts[1]);
            let tok_ref = tok.as_deref();

            let base_q = r#"query($o:String!,$n:String!){repository(owner:$o,name:$n){
                id
                defaultBranchRef{target{... on Commit{history(first:100){nodes{oid committedDate messageHeadline messageBody}}}}}
                mergedPRs: pullRequests(first:25,states:MERGED,orderBy:{field:UPDATED_AT,direction:DESC}){
                    nodes{id number title body mergedAt closingIssuesReferences(first:10){nodes{number}}}
                }
            }}"#;
            let base = match gql_data(tok_ref, base_q, &[("o", owner), ("n", name)]) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("ERR base {repo}: {e}");
                    continue;
                }
            };
            let repo_node = &base["repository"];
            if repo_node.is_null() {
                eprintln!("WARN repo not found: {repo}");
                continue;
            }
            let repo_id = repo_node["id"].as_str().unwrap_or("").to_string();

            let mut issues = Vec::new();
            let mut cursor: Option<String> = None;
            loop {
                let c_str = cursor.as_deref().unwrap_or("");
                let iq = r#"query($o:String!,$n:String!,$c:String){repository(owner:$o,name:$n){
                    issues(first:100,after:$c,orderBy:{field:CREATED_AT,direction:ASC}){
                        pageInfo{hasNextPage endCursor}
                        nodes{id number title state labels(first:10){nodes{name}}}
                    }
                }}"#;
                match gql_data(tok_ref, iq, &[("o", owner), ("n", name), ("c", c_str)]) {
                    Ok(d) => {
                        let conn = &d["repository"]["issues"];
                        if let Some(arr) = conn["nodes"].as_array() {
                            issues.extend(arr.iter().cloned());
                        }
                        if conn["pageInfo"]["hasNextPage"].as_bool() == Some(true) {
                            cursor = conn["pageInfo"]["endCursor"].as_str().map(|s| s.to_string());
                        } else {
                            break;
                        }
                    }
                    Err(e) => {
                        eprintln!("ERR issues {repo}: {e}");
                        break;
                    }
                }
            }

            let mut open_prs = Vec::new();
            let mut cursor: Option<String> = None;
            loop {
                let c_str = cursor.as_deref().unwrap_or("");
                let pq = r#"query($o:String!,$n:String!,$c:String){repository(owner:$o,name:$n){
                    pullRequests(first:100,after:$c,states:OPEN,orderBy:{field:CREATED_AT,direction:ASC}){
                        pageInfo{hasNextPage endCursor}
                        nodes{id number title body isDraft state closingIssuesReferences(first:10){nodes{number}}}
                    }
                }}"#;
                match gql_data(tok_ref, pq, &[("o", owner), ("n", name), ("c", c_str)]) {
                    Ok(d) => {
                        let conn = &d["repository"]["pullRequests"];
                        if let Some(arr) = conn["nodes"].as_array() {
                            open_prs.extend(arr.iter().cloned());
                        }
                        if conn["pageInfo"]["hasNextPage"].as_bool() == Some(true) {
                            cursor = conn["pageInfo"]["endCursor"].as_str().map(|s| s.to_string());
                        } else {
                            break;
                        }
                    }
                    Err(e) => {
                        eprintln!("ERR open_prs {repo}: {e}");
                        break;
                    }
                }
            }

            let mut main_fixed_issues: HashSet<i64> = HashSet::new();
            let mut main_merged_pr_nums: HashSet<i64> = HashSet::new();
            if let Some(commits) =
                repo_node["defaultBranchRef"]["target"]["history"]["nodes"].as_array()
            {
                for c in commits {
                    let h = c["messageHeadline"].as_str().unwrap_or("");
                    let b = c["messageBody"].as_str().unwrap_or("");
                    if h.starts_with("Merge pull request #") {
                        for n in extract_issue_refs(h, false) {
                            main_merged_pr_nums.insert(n);
                        }
                    }
                    for n in extract_issue_refs(h, true)
                        .into_iter()
                        .chain(extract_issue_refs(b, true))
                    {
                        main_fixed_issues.insert(n);
                    }
                }
            }

            let mut merged_prs = repo_node["mergedPRs"]["nodes"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            merged_prs.sort_by(|a, b| {
                let ma = a["mergedAt"].as_str().unwrap_or("");
                let mb = b["mergedAt"].as_str().unwrap_or("");
                mb.cmp(ma)
            });
            for mpr in &merged_prs {
                if let Some(refs) = mpr["closingIssuesReferences"]["nodes"].as_array() {
                    for r in refs {
                        if let Some(num) = r["number"].as_i64() {
                            main_fixed_issues.insert(num);
                        }
                    }
                }
                let t = mpr["title"].as_str().unwrap_or("");
                let b = mpr["body"].as_str().unwrap_or("");
                for n in extract_issue_refs(t, true)
                    .into_iter()
                    .chain(extract_issue_refs(b, true))
                {
                    main_fixed_issues.insert(n);
                }
            }
            merged_prs.truncate(15);

            let mut open_review_issues: HashSet<i64> = HashSet::new();
            let mut open_progress_issues: HashSet<i64> = HashSet::new();
            let mut items_out: Vec<Value> = Vec::new();

            for pr in &open_prs {
                let num = pr["number"].as_i64().unwrap_or(0);
                let title = pr["title"].as_str().unwrap_or("");
                let body = pr["body"].as_str().unwrap_or("");
                let is_draft = pr["isDraft"].as_bool() == Some(true);
                let state = pr["state"].as_str().unwrap_or("OPEN");
                let status = classify_pr_status(
                    state,
                    false,
                    is_draft,
                    title,
                    num,
                    &main_merged_pr_nums,
                );

                let mut ref_nums = Vec::new();
                if let Some(refs) = pr["closingIssuesReferences"]["nodes"].as_array() {
                    for r in refs {
                        if let Some(in_num) = r["number"].as_i64() {
                            ref_nums.push(in_num);
                        }
                    }
                }
                for in_num in extract_issue_refs(title, true)
                    .into_iter()
                    .chain(extract_issue_refs(body, true))
                {
                    ref_nums.push(in_num);
                }
                for in_num in ref_nums {
                    if status == STATUS_IN_PROGRESS {
                        open_progress_issues.insert(in_num);
                    } else if status == STATUS_IN_REVIEW {
                        open_review_issues.insert(in_num);
                    }
                }

                items_out.push(json!({
                    "id": pr["id"],
                    "number": num,
                    "kind": "PullRequest",
                    "status": status,
                }));
            }

            for mpr in &merged_prs {
                let num = mpr["number"].as_i64().unwrap_or(0);
                items_out.push(json!({
                    "id": mpr["id"],
                    "number": num,
                    "kind": "PullRequest",
                    "status": STATUS_DONE,
                }));
            }

            for iss in &issues {
                let num = iss["number"].as_i64().unwrap_or(0);
                let state = iss["state"].as_str().unwrap_or("OPEN");
                let title = iss["title"].as_str().unwrap_or("");
                let labels: Vec<String> = iss["labels"]["nodes"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x["name"].as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();

                let status = classify_issue_status(
                    state,
                    num,
                    title,
                    &labels,
                    &main_fixed_issues,
                    &open_review_issues,
                    &open_progress_issues,
                );

                items_out.push(json!({
                    "id": iss["id"],
                    "number": num,
                    "kind": "Issue",
                    "status": status,
                }));
            }

            let val = json!({
                "repo": repo,
                "repo_id": repo_id,
                "open_issues": issues.iter().filter(|x| x["state"].as_str() == Some("OPEN")).count(),
                "closed_issues": issues.iter().filter(|x| x["state"].as_str() == Some("CLOSED")).count(),
                "open_prs": open_prs.len(),
                "recent_merged_prs": merged_prs.len(),
                "items": items_out,
            });
            results.lock().unwrap().insert(repo, val);
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    let res = results.lock().unwrap();
    if let Some(parent) = Path::new(out_path).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
    }
    let json_str = serde_json::to_string_pretty(&*res).unwrap();
    fs::write(out_path, json_str).map_err(|e| format!("write error: {e}"))?;
    println!("Collected {} repos into {out_path}", res.len());
    Ok(())
}

fn setup_boards_and_links(token: &str, state_file: &str) -> Result<(), String> {
    let data = gql_data(
        Some(token),
        r#"query{organization(login:"atto-lang"){projectsV2(first:50){nodes{
            number title id
            repositories(first:25){nodes{id nameWithOwner}}
            views(first:20){nodes{id name layout number}}
            fields(first:30){nodes{... on ProjectV2SingleSelectField{id name options{id name}}}}
        }}}}"#,
        &[],
    )?;
    let mut projects = data["organization"]["projectsV2"]["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    projects.sort_by_key(|p| p["number"].as_i64().unwrap_or(0));

    let repo_map = project_repo_map();

    let mut repo_ids: HashMap<String, String> = HashMap::new();
    if let Ok(raw) = fs::read_to_string(state_file) {
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            if let Some(obj) = v.as_object() {
                for (k, val) in obj {
                    if let Some(id) = val["repo_id"].as_str() {
                        repo_ids.insert(k.clone(), id.to_string());
                    }
                }
            }
        }
    }

    for proj in projects {
        let num = proj["number"].as_i64().unwrap_or(0);
        let pid = proj["id"].as_str().unwrap_or("");
        let title = proj["title"].as_str().unwrap_or("");
        let views = proj["views"]["nodes"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let has_board = views
            .iter()
            .any(|v| v["layout"].as_str() == Some("BOARD_LAYOUT"));
        let has_table = views
            .iter()
            .any(|v| v["layout"].as_str() == Some("TABLE_LAYOUT"));

        let mut status_field_id = String::new();
        let mut status_opts: HashMap<String, String> = HashMap::new();
        if let Some(fields) = proj["fields"]["nodes"].as_array() {
            for f in fields {
                if f["name"].as_str() == Some("Status") {
                    status_field_id = f["id"].as_str().unwrap_or("").to_string();
                    if let Some(opts) = f["options"].as_array() {
                        for o in opts {
                            if let (Some(n), Some(id)) = (o["name"].as_str(), o["id"].as_str()) {
                                status_opts.insert(n.to_string(), id.to_string());
                            }
                        }
                    }
                }
            }
        }

        let needs_status_upgrade = !status_opts.contains_key(STATUS_BACKLOG)
            || !status_opts.contains_key(STATUS_READY)
            || !status_opts.contains_key(STATUS_IN_REVIEW);

        if needs_status_upgrade && !status_field_id.is_empty() {
            let backlog_id = status_opts
                .get(STATUS_BACKLOG)
                .or_else(|| status_opts.get("Todo"))
                .cloned()
                .unwrap_or_else(|| "f75ad846".to_string());
            let in_prog_id = status_opts
                .get(STATUS_IN_PROGRESS)
                .or_else(|| status_opts.get("In Progress"))
                .cloned()
                .unwrap_or_else(|| "47fc9ee4".to_string());
            let done_id = status_opts
                .get(STATUS_DONE)
                .cloned()
                .unwrap_or_else(|| "98236657".to_string());

            let ready_opt = if let Some(rid) = status_opts.get(STATUS_READY) {
                format!(
                    r#"{{id: "{rid}", name: "Ready", color: BLUE, description: "This is ready to be picked up"}}"#
                )
            } else {
                r#"{name: "Ready", color: BLUE, description: "This is ready to be picked up"}"#
                    .to_string()
            };
            let review_opt = if let Some(rid) = status_opts.get(STATUS_IN_REVIEW) {
                format!(
                    r#"{{id: "{rid}", name: "In review", color: PURPLE, description: "This item is in review"}}"#
                )
            } else {
                r#"{name: "In review", color: PURPLE, description: "This item is in review"}"#
                    .to_string()
            };

            let mut muts = vec![format!(
                r#"f: updateProjectV2Field(input:{{
                    fieldId: "{status_field_id}",
                    singleSelectOptions: [
                        {{id: "{backlog_id}", name: "Backlog", color: GREEN, description: "This item hasn't been started"}},
                        {ready_opt},
                        {{id: "{in_prog_id}", name: "In progress", color: YELLOW, description: "This is actively being worked on"}},
                        {review_opt},
                        {{id: "{done_id}", name: "Done", color: ORANGE, description: "This has been completed"}}
                    ]
                }}){{projectV2Field{{... on ProjectV2SingleSelectField{{id}}}}}}"#
            )];

            if !has_board {
                if let Some(v1) = views.iter().find(|v| v["number"].as_i64() == Some(1)) {
                    let vid = v1["id"].as_str().unwrap_or("");
                    muts.push(format!(
                        r#"v1: updateProjectV2View(input:{{viewId: "{vid}", name: "Kanban board", layout: BOARD_LAYOUT}}){{projectV2View{{id layout}}}}"#
                    ));
                    muts.push(format!(
                        r#"v2: createProjectV2View(input:{{projectId: "{pid}", name: "Table", layout: TABLE_LAYOUT}}){{projectV2View{{id layout}}}}"#
                    ));
                }
            } else if num == 28
                && !views
                    .iter()
                    .any(|v| v["name"].as_str() == Some("Kanban board"))
            {
                muts.push(format!(
                    r#"vk: createProjectV2View(input:{{projectId: "{pid}", name: "Kanban board", layout: BOARD_LAYOUT}}){{projectV2View{{id layout}}}}"#
                ));
            } else if !has_table {
                muts.push(format!(
                    r#"vt: createProjectV2View(input:{{projectId: "{pid}", name: "Table", layout: TABLE_LAYOUT}}){{projectV2View{{id layout}}}}"#
                ));
            }

            let q = format!("mutation{{\n{}\n}}", muts.join("\n"));
            match gql_data(Some(token), &q, &[]) {
                Ok(_) => println!("#{num} ({title}): upgraded Status & Kanban views"),
                Err(e) => eprintln!("ERR #{num} view/field: {e}"),
            }
            thread::sleep(Duration::from_millis(120));
        } else if !has_board {
            if let Some(v1) = views.iter().find(|v| v["number"].as_i64() == Some(1)) {
                let vid = v1["id"].as_str().unwrap_or("");
                let q = format!(
                    r#"mutation{{
                        v1: updateProjectV2View(input:{{viewId: "{vid}", name: "Kanban board", layout: BOARD_LAYOUT}}){{projectV2View{{id layout}}}}
                        v2: createProjectV2View(input:{{projectId: "{pid}", name: "Table", layout: TABLE_LAYOUT}}){{projectV2View{{id layout}}}}
                    }}"#
                );
                let _ = gql_data(Some(token), &q, &[]);
                println!("#{num} ({title}): updated View 1 to Kanban board");
            }
        }

        let currently_linked: HashMap<String, String> = proj["repositories"]["nodes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|r| {
                        Some((
                            r["nameWithOwner"].as_str()?.to_string(),
                            r["id"].as_str()?.to_string(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();

        if num == 3 {
            if let Some(rs_id) = currently_linked.get("atto-lang/atto-source.rs") {
                let q = format!(
                    r#"mutation{{unlinkProjectV2FromRepository(input:{{projectId:"{pid}",repositoryId:"{rs_id}"}}){{clientMutationId}}}}"#
                );
                let _ = gql_data(Some(token), &q, &[]);
                println!("#3: unlinked atto-lang/atto-source.rs");
            }
        }

        if let Some(target_repos) = repo_map.get(&num) {
            let mut linked_count = currently_linked.len();
            for r in target_repos {
                if currently_linked.contains_key(*r) {
                    continue;
                }
                if linked_count >= 20 {
                    break;
                }
                if let Some(rid) = repo_ids.get(*r) {
                    let q = format!(
                        r#"mutation{{linkProjectV2ToRepository(input:{{projectId:"{pid}",repositoryId:"{rid}"}}){{clientMutationId}}}}"#
                    );
                    match gql_data(Some(token), &q, &[]) {
                        Ok(_) => {
                            linked_count += 1;
                            println!("#{num}: linked {r}");
                        }
                        Err(e) => eprintln!("WARN #{num} link {r}: {e}"),
                    }
                    thread::sleep(Duration::from_millis(80));
                }
            }
        }
    }
    Ok(())
}

fn sync_all_projects(token: &str, state_file: &str, dry_run: bool) -> Result<(), String> {
    let raw = fs::read_to_string(state_file).map_err(|e| format!("read {state_file}: {e}"))?;
    let repo_state: BTreeMap<String, Value> =
        serde_json::from_str(&raw).map_err(|e| format!("parse {state_file}: {e}"))?;

    let mut global_item_lookup: HashMap<String, (String, i64, String)> = HashMap::new();
    for (repo_name, rval) in &repo_state {
        if let Some(arr) = rval["items"].as_array() {
            for it in arr {
                if let Some(cid) = it["id"].as_str() {
                    let num = it["number"].as_i64().unwrap_or(0);
                    let st = it["status"].as_str().unwrap_or(STATUS_BACKLOG).to_string();
                    global_item_lookup.insert(cid.to_string(), (repo_name.clone(), num, st));
                }
            }
        }
    }

    let data = gql_data(
        Some(token),
        r#"query{organization(login:"atto-lang"){projectsV2(first:50){nodes{
            number title id
            fields(first:30){nodes{... on ProjectV2SingleSelectField{id name options{id name}}}}
        }}}}"#,
        &[],
    )?;
    let mut projects = data["organization"]["projectsV2"]["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    projects.sort_by_key(|p| p["number"].as_i64().unwrap_or(0));

    let repo_map = project_repo_map();

    for proj in projects {
        let num = proj["number"].as_i64().unwrap_or(0);
        let pid = proj["id"].as_str().unwrap_or("");
        let title = proj["title"].as_str().unwrap_or("");

        let mut status_field_id = String::new();
        let mut status_opt_ids: HashMap<String, String> = HashMap::new();
        if let Some(fields) = proj["fields"]["nodes"].as_array() {
            for f in fields {
                if f["name"].as_str() == Some("Status") {
                    status_field_id = f["id"].as_str().unwrap_or("").to_string();
                    if let Some(opts) = f["options"].as_array() {
                        for o in opts {
                            if let (Some(n), Some(id)) = (o["name"].as_str(), o["id"].as_str()) {
                                status_opt_ids.insert(n.to_string(), id.to_string());
                            }
                        }
                    }
                }
            }
        }
        if status_field_id.is_empty() {
            eprintln!("WARN #{num} ({title}): no Status field");
            continue;
        }

        let mut existing_items = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let c_str = cursor.as_deref().unwrap_or("");
            let q = r#"query($id:ID!,$c:String){node(id:$id){... on ProjectV2{
                items(first:100,after:$c){
                    pageInfo{hasNextPage endCursor}
                    nodes{
                        id
                        fieldValues(first:8){nodes{... on ProjectV2ItemFieldSingleSelectValue{
                            field{... on ProjectV2SingleSelectField{name}}
                            name
                        }}}
                        content{
                            __typename
                            ... on Issue{id number state title repository{nameWithOwner}}
                            ... on PullRequest{id number state merged isDraft title repository{nameWithOwner}}
                        }
                    }
                }
            }}}"#;
            let d = gql_data(Some(token), q, &[("id", pid), ("c", c_str)])?;
            let conn = &d["node"]["items"];
            if let Some(arr) = conn["nodes"].as_array() {
                existing_items.extend(arr.iter().cloned());
            }
            if conn["pageInfo"]["hasNextPage"].as_bool() == Some(true) {
                cursor = conn["pageInfo"]["endCursor"]
                    .as_str()
                    .map(|s| s.to_string());
            } else {
                break;
            }
        }

        let mut existing_content_ids: HashSet<String> = HashSet::new();
        let mut status_updates: Vec<(String, String)> = Vec::new();

        for it in &existing_items {
            let item_id = it["id"].as_str().unwrap_or("").to_string();
            let c = &it["content"];
            let typ = c["__typename"].as_str().unwrap_or("");
            if typ != "Issue" && typ != "PullRequest" {
                continue;
            }
            let cid = c["id"].as_str().unwrap_or("").to_string();
            if cid.is_empty() {
                continue;
            }
            existing_content_ids.insert(cid.clone());

            let mut cur_status = String::new();
            if let Some(fvs) = it["fieldValues"]["nodes"].as_array() {
                for fv in fvs {
                    if fv["field"]["name"].as_str() == Some("Status") {
                        cur_status = fv["name"].as_str().unwrap_or("").to_string();
                    }
                }
            }

            let desired_status = if let Some((_, _, st)) = global_item_lookup.get(&cid) {
                st.clone()
            } else if typ == "PullRequest" {
                if c["merged"].as_bool() == Some(true) || c["state"].as_str() == Some("CLOSED") {
                    STATUS_DONE.to_string()
                } else {
                    let t = c["title"].as_str().unwrap_or("");
                    if c["isDraft"].as_bool() == Some(true) || is_draft_title(t) {
                        STATUS_IN_PROGRESS.to_string()
                    } else {
                        STATUS_IN_REVIEW.to_string()
                    }
                }
            } else if c["state"].as_str() == Some("CLOSED") {
                STATUS_DONE.to_string()
            } else {
                let t = c["title"].as_str().unwrap_or("");
                if is_ready_issue(t, &[]) {
                    STATUS_READY.to_string()
                } else {
                    STATUS_BACKLOG.to_string()
                }
            };

            if cur_status != desired_status {
                if let Some(opt_id) = status_opt_ids.get(&desired_status) {
                    status_updates.push((item_id, opt_id.clone()));
                }
            }
        }

        let mut to_add: Vec<(String, String)> = Vec::new();
        if let Some(repos) = repo_map.get(&num) {
            for r in repos {
                if let Some(rval) = repo_state.get(*r) {
                    if let Some(arr) = rval["items"].as_array() {
                        for it in arr {
                            let cid = it["id"].as_str().unwrap_or("");
                            if cid.is_empty() || existing_content_ids.contains(cid) {
                                continue;
                            }
                            existing_content_ids.insert(cid.to_string());
                            let st = it["status"].as_str().unwrap_or(STATUS_BACKLOG).to_string();
                            to_add.push((cid.to_string(), st));
                        }
                    }
                }
            }
        }

        if dry_run {
            println!(
                "DRY #{num:<2} {title:<48} existing={:<4} status_updates={:<4} to_add={}",
                existing_items.len(),
                status_updates.len(),
                to_add.len()
            );
            continue;
        }

        let mut added_ok = 0usize;
        for chunk in to_add.chunks(15) {
            let mut muts = Vec::new();
            for (idx, (cid, _)) in chunk.iter().enumerate() {
                muts.push(format!(
                    r#"a{idx}: addProjectV2ItemById(input:{{projectId:"{pid}",contentId:"{cid}"}}){{item{{id}}}}"#
                ));
            }
            let q = format!("mutation{{\n{}\n}}", muts.join("\n"));
            match gql_data(Some(token), &q, &[]) {
                Ok(d) => {
                    for (idx, (_, desired_st)) in chunk.iter().enumerate() {
                        let key = format!("a{idx}");
                        if let Some(new_id) = d[&key]["item"]["id"].as_str() {
                            added_ok += 1;
                            if let Some(opt_id) = status_opt_ids.get(desired_st) {
                                status_updates.push((new_id.to_string(), opt_id.clone()));
                            }
                        }
                    }
                }
                Err(e) => eprintln!("ERR #{num} add chunk: {e}"),
            }
            thread::sleep(Duration::from_millis(150));
        }

        let mut updated_ok = 0usize;
        for chunk in status_updates.chunks(20) {
            let mut muts = Vec::new();
            for (idx, (item_id, opt_id)) in chunk.iter().enumerate() {
                muts.push(format!(
                    r#"u{idx}: updateProjectV2ItemFieldValue(input:{{projectId:"{pid}",itemId:"{item_id}",fieldId:"{status_field_id}",value:{{singleSelectOptionId:"{opt_id}"}}}}){{projectV2Item{{id}}}}"#
                ));
            }
            let q = format!("mutation{{\n{}\n}}", muts.join("\n"));
            match gql_data(Some(token), &q, &[]) {
                Ok(d) => {
                    for idx in 0..chunk.len() {
                        let key = format!("u{idx}");
                        if d[&key]["projectV2Item"]["id"].is_string() {
                            updated_ok += 1;
                        }
                    }
                }
                Err(e) => eprintln!("ERR #{num} update chunk: {e}"),
            }
            thread::sleep(Duration::from_millis(150));
        }

        println!(
            "SYNCED #{num:<2} ({title}): existing={} added={}/{} status_updated={}/{}",
            existing_items.len(),
            added_ok,
            to_add.len(),
            updated_ok,
            status_updates.len()
        );
    }

    Ok(())
}

fn verify_projects(token: &str, out_path: &str) -> Result<(), String> {
    let data = gql_data(
        Some(token),
        r#"query{organization(login:"atto-lang"){projectsV2(first:50){nodes{
            number title id
            views(first:20){nodes{name layout number}}
        }}}}"#,
        &[],
    )?;
    let mut projects = data["organization"]["projectsV2"]["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    projects.sort_by_key(|p| p["number"].as_i64().unwrap_or(0));

    let results: Arc<Mutex<Vec<(i64, Value)>>> = Arc::new(Mutex::new(Vec::new()));
    let queue: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(projects));

    let mut handles = Vec::new();
    for _ in 0..6 {
        let token = token.to_string();
        let queue = Arc::clone(&queue);
        let results = Arc::clone(&results);
        handles.push(thread::spawn(move || loop {
            let proj = {
                let mut q = queue.lock().unwrap();
                if q.is_empty() {
                    break;
                }
                q.remove(0)
            };
            let num = proj["number"].as_i64().unwrap_or(0);
            let pid = proj["id"].as_str().unwrap_or("");
            let mut items = Vec::new();
            let mut cursor: Option<String> = None;
            loop {
                let c_str = cursor.as_deref().unwrap_or("");
                let q = r#"query($id:ID!,$c:String){node(id:$id){... on ProjectV2{
                    items(first:100,after:$c){
                        pageInfo{hasNextPage endCursor}
                        nodes{
                            id
                            fieldValues(first:8){nodes{... on ProjectV2ItemFieldSingleSelectValue{
                                field{... on ProjectV2SingleSelectField{name}}
                                name
                            }}}
                            content{
                                __typename
                                ... on Issue{number state}
                                ... on PullRequest{number state merged}
                                ... on DraftIssue{title}
                            }
                        }
                    }
                }}}"#;
                match gql_data(Some(&token), q, &[("id", pid), ("c", c_str)]) {
                    Ok(d) => {
                        let conn = &d["node"]["items"];
                        if let Some(arr) = conn["nodes"].as_array() {
                            items.extend(arr.iter().cloned());
                        }
                        if conn["pageInfo"]["hasNextPage"].as_bool() == Some(true) {
                            cursor = conn["pageInfo"]["endCursor"]
                                .as_str()
                                .map(|s| s.to_string());
                        } else {
                            break;
                        }
                    }
                    Err(e) => {
                        eprintln!("ERR verify #{num}: {e}");
                        break;
                    }
                }
            }
            let mut status_counts: BTreeMap<String, usize> = BTreeMap::new();
            let mut done_mismatches = 0usize;
            for it in &items {
                let c = &it["content"];
                let typ = c["__typename"].as_str().unwrap_or("");
                let mut st = "NONE".to_string();
                if let Some(fvs) = it["fieldValues"]["nodes"].as_array() {
                    for fv in fvs {
                        if fv["field"]["name"].as_str() == Some("Status") {
                            if let Some(n) = fv["name"].as_str() {
                                st = n.to_string();
                            }
                        }
                    }
                }
                *status_counts.entry(st.clone()).or_insert(0) += 1;
                if ((typ == "Issue" && c["state"].as_str() == Some("CLOSED"))
                    || (typ == "PullRequest"
                        && (c["merged"].as_bool() == Some(true)
                            || c["state"].as_str() == Some("CLOSED"))))
                    && st != STATUS_DONE
                {
                    done_mismatches += 1;
                }
            }
            let has_board = proj["views"]["nodes"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .any(|v| v["layout"].as_str() == Some("BOARD_LAYOUT"))
                })
                .unwrap_or(false);
            let out = json!({
                "number": num,
                "title": proj["title"],
                "has_board_layout": has_board,
                "total_items": items.len(),
                "status_counts": status_counts,
                "done_mismatches": done_mismatches,
            });
            results.lock().unwrap().push((num, out));
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    let mut res = results.lock().unwrap();
    res.sort_by_key(|(n, _)| *n);
    let vals: Vec<Value> = res.iter().map(|(_, v)| v.clone()).collect();
    if let Some(parent) = Path::new(out_path).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
    }
    fs::write(out_path, serde_json::to_string_pretty(&vals).unwrap())
        .map_err(|e| format!("write {out_path}: {e}"))?;
    for v in &vals {
        println!(
            "#{:<2} board={} total={:<4} done_mismatch={} statuses={} | {}",
            v["number"].as_i64().unwrap_or(0),
            v["has_board_layout"].as_bool().unwrap_or(false),
            v["total_items"].as_u64().unwrap_or(0),
            v["done_mismatches"].as_u64().unwrap_or(0),
            v["status_counts"],
            v["title"].as_str().unwrap_or("")
        );
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let env_state = env::var("ATTO_PROJ_STATE_FILE").ok();
    let cfg = match parse_args(&args, env_state.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            print_usage();
            std::process::exit(2);
        }
    };

    match cfg.action {
        CommandAction::Help => print_usage(),
        CommandAction::CollectRepos => {
            let read_tok = env::var("ATTO_READ_TOKEN").ok();
            if let Err(e) = collect_repo_state(read_tok.as_deref(), &cfg.state_file) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        CommandAction::SetupBoards => {
            let token = env::var("GH_TOKEN").expect("GH_TOKEN env var required");
            if let Err(e) = setup_boards_and_links(&token, &cfg.state_file) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        CommandAction::DryRun => {
            let token = env::var("GH_TOKEN").expect("GH_TOKEN env var required");
            if let Err(e) = sync_all_projects(&token, &cfg.state_file, true) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        CommandAction::Sync => {
            let token = env::var("GH_TOKEN").expect("GH_TOKEN env var required");
            if let Err(e) = sync_all_projects(&token, &cfg.state_file, false) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        CommandAction::Verify => {
            let token = env::var("GH_TOKEN").expect("GH_TOKEN env var required");
            if let Err(e) = verify_projects(&token, &cfg.verify_file) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
    }
}
