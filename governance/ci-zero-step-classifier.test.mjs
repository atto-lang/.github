import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { classifyJobEvidence } from './ci-zero-step-classifier.mjs';

const job = (id, steps, conclusion = 'success', runner_id = 1001) => ({
  id, name: `job-${id}`, steps, status: 'completed', conclusion, runner_id,
});
const complete = jobs => ({ total_count: jobs.length, jobs });
const done = (name) => ({ name, status: 'completed', conclusion: 'success' });
const failed = (name) => ({ name, status: 'completed', conclusion: 'failure' });

test('zero-step failure is NOT_EXECUTED, never source failure', () => {
  assert.equal(classifyJobEvidence(complete([job(1, null, 'failure', 0)])).status, 'NOT_EXECUTED');
});
test('empty successful job is not a passing test', () => {
  assert.equal(classifyJobEvidence(complete([job(1, [], 'success')])).status, 'NOT_EXECUTED');
});
test('no job records fail closed', () => {
  assert.equal(classifyJobEvidence(complete([])).status, 'NOT_EXECUTED');
});
test('an empty REST job page contradicting a positive total is incomplete, never zero-step', () => {
  for (const total_count of [1, 101, -1, NaN]) {
    const verdict = classifyJobEvidence({total_count, jobs: []});
    assert.equal(verdict.status, 'INCOMPLETE_JOB_EVIDENCE');
    assert.equal(verdict.returned_jobs, 0);
  }
  assert.equal(classifyJobEvidence({total_count: 0, jobs: []}).status, 'NOT_EXECUTED');
});
test('missing or invalid REST job list is incomplete, not evidence of zero runners', () => {
  for (const input of [{total_count: 1}, {total_count: 0, jobs: null},
                        {total_count: 0, jobs: 'not-an-array'}]) {
    assert.equal(classifyJobEvidence(input).status, 'INCOMPLETE_JOB_EVIDENCE');
  }
});

test('a missing runner ID with completed steps is INCOMPLETE evidence, not zero-step', () => {
  assert.equal(classifyJobEvidence(complete([job(1, [done('checkout')], 'success', null)])).status, 'INCOMPLETE_JOB_EVIDENCE');
});
test('missing runner metadata never authorizes a pass', () => {
  const j = job(1, [done('checkout')]);
  delete j.runner_id;
  assert.equal(classifyJobEvidence(complete([j])).status, 'INCOMPLETE_JOB_EVIDENCE');
});
test('runner_id zero with purported executed steps is inconsistent', () => {
  assert.equal(classifyJobEvidence(complete([job(1, [done('cargo test')], 'success', 0)])).status, 'INCONSISTENT_JOB_EVIDENCE');
});
test('one zero-step job blocks an otherwise green matrix', () => {
  const result = classifyJobEvidence(complete([job(1, [done('test')]), job(2, null, 'failure')]));
  assert.equal(result.status, 'NOT_EXECUTED');
  assert.deepEqual(result.job_ids, [2]);
});
test('a zero-step job cannot hide a genuine concurrent test failure', () => {
  const result = classifyJobEvidence({ total_count: 2, jobs: [
    job(1, [done('checkout'), failed('compiler test')], 'failure'),
    job(2, [], 'failure', 0),
  ] });
  assert.equal(result.status, 'MIXED_ADMISSION_AND_TEST_FAILURE');
  assert.deepEqual(result.failed_job_ids, [1]);
  assert.deepEqual(result.job_ids, [2]);
  assert.equal(result.total_steps, 2);
});
test('a real stepful test failure is a failure', () => {
  const result = classifyJobEvidence(complete([job(1, [done('checkout'), failed('cargo test')], 'failure')]));
  assert.equal(result.status, 'TEST_FAILED');
  assert.equal(result.total_steps, 2);
});
test('success job containing a failed step is inconsistent, not passing', () => {
  assert.equal(classifyJobEvidence(complete([job(1, [done('checkout'), failed('test')])])).status, 'INCONSISTENT_JOB_EVIDENCE');
});
test('a missing step result blocks pass even if the job claims success', () => {
  assert.equal(classifyJobEvidence(complete([job(1, [done('checkout'), { name: 'test', status: 'in_progress', conclusion: null }])])).status, 'PENDING_OR_INCONCLUSIVE');
});
test('a cancelled stepful job cannot pass', () => {
  assert.equal(classifyJobEvidence(complete([job(1, [done('checkout')], 'cancelled')])).status, 'PENDING_OR_INCONCLUSIVE');
});
test('a job with non-completed status and success conclusion is inconclusive', () => {
  const j = job(1, [done('test')]);
  j.status = 'in_progress';
  assert.equal(classifyJobEvidence(complete([j])).status, 'PENDING_OR_INCONCLUSIVE');
});
test('a job with only skipped steps never passes', () => {
  const j = job(1, [{ name: 'test', status: 'completed', conclusion: 'skipped' }]);
  const result = classifyJobEvidence(complete([j]));
  assert.equal(result.status, 'PENDING_OR_INCONCLUSIVE');
  assert.equal(result.skipped_steps, 1);
});
test('an all-skipped second job cannot be hidden behind a successful first job', () => {
  const jobs = [job(1, [done('real test')]), job(2, [{ name: 'skipped test', status: 'completed', conclusion: 'skipped' }])];
  assert.equal(classifyJobEvidence(complete(jobs)).status, 'PENDING_OR_INCONCLUSIVE');
});
test('a partial first page cannot report success', () => {
  const input = { total_count: 2, jobs: [job(1, [done('test')])] };
  assert.equal(classifyJobEvidence(input).status, 'INCOMPLETE_JOB_EVIDENCE');
});
test('malformed or negative count cannot report success', () => {
  assert.equal(classifyJobEvidence({ total_count: -1, jobs: [job(1, [done('test')])] }).status, 'INCOMPLETE_JOB_EVIDENCE');
});
test('duplicate job ID means incomplete data', () => {
  assert.equal(classifyJobEvidence(complete([job(1, [done('test')]), job(1, [done('test')])])).status, 'INCOMPLETE_JOB_EVIDENCE');
});
test('malformed nested job cannot report success', () => {
  assert.equal(classifyJobEvidence(complete([job(1, [done('test')]), null])).status, 'INCOMPLETE_JOB_EVIDENCE');
});
test('fully completed credible metadata means stepful report only, not source proof', () => {
  const result = classifyJobEvidence({ total_count: 1, jobs: [job(1, [done('checkout'), done('test')])] });
  assert.equal(result.status, 'STEPFUL_RUN_REPORTED_SUCCESS');
  assert.equal(result.total_steps, 2);
  assert.match(result.reason, /source and coverage unverified/);
});
test('successful job with optional skips surfaces those skipped steps', () => {
  const result = classifyJobEvidence({ total_count: 1, jobs: [job(1, [done('test'), { status: 'completed', conclusion: 'skipped' }])] });
  assert.equal(result.status, 'STEPFUL_RUN_REPORTED_SUCCESS');
  assert.equal(result.skipped_steps, 1);
});

test('missing REST total_count cannot be green', () => {
  const result = classifyJobEvidence({ jobs: [job(1, [done('cargo test')])] });
  assert.equal(result.status, 'INCOMPLETE_JOB_EVIDENCE');
});
test('caller-supplied complete jobs array is reported as unverified stepful metadata', () => {
  assert.equal(classifyJobEvidence([job(1, [done('test')])]).status, 'STEPFUL_RUN_REPORTED_SUCCESS');
});
test('missing job ID cannot be green', () => {
  const j = job(1, [done('test')]);
  delete j.id;
  assert.equal(classifyJobEvidence({ total_count: 1, jobs: [j] }).status, 'INCOMPLETE_JOB_EVIDENCE');
});
test('invalid job ID cannot be green', () => {
  const j = job(1, [done('test')]);
  j.id = -1;
  assert.equal(classifyJobEvidence({ total_count: 1, jobs: [j] }).status, 'INCOMPLETE_JOB_EVIDENCE');
});

const script = fileURLToPath(new URL('./ci-zero-step-classifier.mjs', import.meta.url));
const relativeScript = relative(process.cwd(), script);

function executeWith(input, raw = false) {
  const dir = mkdtempSync(join(tmpdir(), 'atto-zero-step-policy-'));
  const path = join(dir, 'jobs.json');
  try {
    writeFileSync(path, raw ? input : JSON.stringify(input));
    // Critical regression: relative process.argv[1] must execute the CLI,
    // not silently skip the main block and return exit code zero.
    return spawnSync(process.execPath, [relativeScript, path], { cwd: process.cwd(), encoding: 'utf8' });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
test('actual CLI invoked by relative path produces a verdict, not silent success', () => {
  const output = executeWith({ total_count: 1, jobs: [job(1, [done('cargo test')])] });
  assert.equal(output.status, 0, output.stderr);
  assert.equal(JSON.parse(output.stdout).status, 'STEPFUL_RUN_REPORTED_SUCCESS');
});
test('actual CLI exits 2 for zero-step evidence', () => {
  const output = executeWith({ total_count: 1, jobs: [job(1, null, 'failure', 0)] });
  assert.equal(output.status, 2);
  assert.equal(JSON.parse(output.stdout).status, 'NOT_EXECUTED');
});
test('actual CLI exits 1 on a real stepful failure', () => {
  const output = executeWith(complete([job(1, [failed('cargo test')], 'failure')]));
  assert.equal(output.status, 1);
  assert.equal(JSON.parse(output.stdout).status, 'TEST_FAILED');
});
test('actual CLI exits 1 for mixed executed failure and admission failure', () => {
  const output = executeWith({ total_count: 2, jobs: [
    job(1, [failed('cargo test')], 'failure'), job(2, null, 'failure', 0),
  ] });
  assert.equal(output.status, 1);
  const verdict = JSON.parse(output.stdout);
  assert.equal(verdict.status, 'MIXED_ADMISSION_AND_TEST_FAILURE');
  assert.deepEqual(verdict.failed_job_ids, [1]);
  assert.deepEqual(verdict.job_ids, [2]);
});
test('actual CLI exits 2 on truncated data', () => {
  const output = executeWith({ total_count: 2, jobs: [job(1, [done('cargo test')])] });
  assert.equal(output.status, 2);
  assert.equal(JSON.parse(output.stdout).status, 'INCOMPLETE_JOB_EVIDENCE');
});
test('invalid JSON is never a pass', () => {
  const output = executeWith('{broken json}', true);
  assert.equal(output.status, 2);
  assert.match(output.stderr, /INCONCLUSIVE/);
});

test('missing count cannot establish zero jobs, failed admission, or a full failed matrix', () => {
  for (const jobs of [[], [job(1, [], 'failure', 0)], [job(1, [failed('cargo test')], 'failure')]]) {
    const result = classifyJobEvidence({ jobs });
    assert.equal(result.status, 'INCOMPLETE_JOB_EVIDENCE');
    assert.equal(result.returned_jobs, jobs.length);
  }
});
test('missing count CLI exits inconclusive rather than reporting a definitive test failure', () => {
  const output = executeWith({ jobs: [job(1, [failed('cargo test')], 'failure')] });
  assert.equal(output.status, 2);
  assert.equal(JSON.parse(output.stdout).status, 'INCOMPLETE_JOB_EVIDENCE');
});

test('completed failed job without an executed failed step is inconclusive', () => {
  for (const steps of [[{status:'completed', conclusion:'skipped'}],
                        [done('setup')], [{status:'in_progress', conclusion:null}]]) {
    assert.equal(classifyJobEvidence(complete([job(1, steps, 'failure')])).status,
      'PENDING_OR_INCONCLUSIVE');
  }
});
test('unfinished job with failure conclusion is not a definitive failure', () => {
  const j = job(1, [failed('test')], 'failure');
  j.status = 'in_progress';
  assert.equal(classifyJobEvidence(complete([j])).status, 'PENDING_OR_INCONCLUSIVE');
});
test('bounded classifier failure witness model, including mixed matrices', () => {
  const statuses = ['completed','in_progress','queued'];
  const conclusions = ['failure','timed_out','success','cancelled',null];
  const steps = [[], [{status:'completed',conclusion:'skipped'}],
    [done('setup')], [failed('test')], [{status:'in_progress',conclusion:null}],
    [{status:'completed',conclusion:'timed_out'}], [done('setup'),failed('test')]];
  let checked = 0;
  for (const status of statuses) for (const conclusion of conclusions)
    for (const records of steps) for (const runner of [0,42,null])
      for (const mixed of [false,true]) {
        const j = {...job(1,records,conclusion,runner),status};
        const jobs = mixed ? [j,job(2,[],'failure',0)] : [j];
        const observed = classifyJobEvidence(complete(jobs)).status;
        const failure = status === 'completed' && ['failure','timed_out'].includes(conclusion)
          && runner === 42 && records.some(s => s.status === 'completed'
            && ['failure','timed_out'].includes(s.conclusion));
        assert.equal(['TEST_FAILED','MIXED_ADMISSION_AND_TEST_FAILURE'].includes(observed),
          failure, JSON.stringify({status,conclusion,records,runner,mixed}));
        checked++;
      }
  assert.equal(checked,630);
});

test('missing and malformed steps are incomplete even beside a real zero-step job', () => {
  for (const records of [undefined, {}, false, '', 0]) {
    const malformed = job(1, records, 'failure', 0);
    if (records === undefined) delete malformed.steps;
    for (const jobs of [[malformed], [malformed, job(2, [], 'failure', 0)]]) {
      const observed = classifyJobEvidence(complete(jobs));
      assert.equal(observed.status, 'INCOMPLETE_JOB_EVIDENCE');
      assert.deepEqual(observed.job_ids, [1]);
    }
  }
});
test('queued or running empty jobs are pending, not terminal admission failures', () => {
  for (const status of ['queued','in_progress','waiting']) for (const records of [null,[]]) {
    const j = {...job(1, records, null, 0), status};
    assert.equal(classifyJobEvidence(complete([j])).status, 'PENDING_OR_INCONCLUSIVE');
  }
});
test('noncompleted skipped record cannot authorize a stepful success', () => {
  const j = job(1, [done('checkout'), {status:'in_progress',conclusion:'skipped'}]);
  assert.equal(classifyJobEvidence(complete([j])).status, 'PENDING_OR_INCONCLUSIVE');
});
test('CLI does not start zero-step recovery from a malformed steps field', () => {
  const output = executeWith(complete([job(1, {}, 'failure', 0)]));
  assert.equal(output.status, 2);
  assert.equal(JSON.parse(output.stdout).status, 'INCOMPLETE_JOB_EVIDENCE');
});

test('bounded evidence shape model: missing, pending, terminal and skipped records', () => {
  const success = done('test');
  const fail = failed('test');
  const skip = {status:'completed',conclusion:'skipped'};
  let checked = 0;
  for (const status of ['completed','queued','in_progress'])
    for (const conclusion of ['success','failure','timed_out','cancelled',null])
      for (const records of [undefined,null,[],{},false,'',[success],[fail],[skip],
                              [success,{status:'in_progress',conclusion:'skipped'}]])
        for (const runner_id of [0,42,null]) {
          const j = {...job(1,records,conclusion,runner_id), status, runner_id};
          let expected;
          if (records !== null && !Array.isArray(records)) expected = 'INCOMPLETE_JOB_EVIDENCE';
          else if (records === null || records.length === 0)
            expected = status === 'completed' ? 'NOT_EXECUTED' : 'PENDING_OR_INCONCLUSIVE';
          else if (runner_id === null) expected = 'INCOMPLETE_JOB_EVIDENCE';
          else if (runner_id === 0) expected = 'INCONSISTENT_JOB_EVIDENCE';
          else if (conclusion === 'success' && records.includes(fail)) expected = 'INCONSISTENT_JOB_EVIDENCE';
          else if (status === 'completed' && ['failure','timed_out'].includes(conclusion) && records.includes(fail))
            expected = 'TEST_FAILED';
          else if (status === 'completed' && conclusion === 'success' && records.length === 1 && records[0] === success)
            expected = 'STEPFUL_RUN_REPORTED_SUCCESS';
          else expected = 'PENDING_OR_INCONCLUSIVE';
          assert.equal(classifyJobEvidence(complete([j])).status, expected, JSON.stringify(j));
          checked++;
        }
  assert.equal(checked, 450);
});

test('a skipped dependency job does not establish runner-admission failure', () => {
  assert.equal(classifyJobEvidence(complete([job(1, [], 'skipped', 0)])).status,
    'PENDING_OR_INCONCLUSIVE');
});
test('mixed job evidence preserves real failure IDs without certifying incomplete metadata', () => {
  const jobs = [job(1, [], 'failure', 0), job(2, [failed('test')], 'failure'),
                job(3, [done('test')], 'success', null)];
  const verdict = classifyJobEvidence(complete(jobs));
  assert.equal(verdict.status, 'INCOMPLETE_JOB_EVIDENCE');
  assert.deepEqual(verdict.failed_job_ids, [2]);
  assert.deepEqual(verdict.zero_step_job_ids, [1]);
  assert.deepEqual(verdict.job_ids, [3]);
  jobs[2].runner_id = 0;
  const inconsistent = classifyJobEvidence(complete(jobs));
  assert.equal(inconsistent.status, 'INCONSISTENT_JOB_EVIDENCE');
  assert.deepEqual(inconsistent.failed_job_ids, [2]);
  assert.deepEqual(inconsistent.zero_step_job_ids, [1]);
});
test('bounded three-job evidence matrix preserves diagnostic precedence', () => {
  const cases = {
    good: id => job(id, [done('test')]),
    zero: id => job(id, [], 'failure', 0),
    failed: id => job(id, [failed('test')], 'failure'),
    missing: id => job(id, [done('test')], 'success', null),
    inconsistent: id => job(id, [done('test')], 'success', 0),
    malformed: id => job(id, {}, 'failure', 0),
    skipped: id => job(id, [], 'skipped', 0),
    pending: id => ({...job(id, [], null, 0), status:'queued'}),
  };
  const kinds = Object.keys(cases);
  let count = 0;
  for (const a of kinds) for (const b of kinds) for (const c of kinds) {
    const keys = [a,b,c];
    const expected = keys.includes('missing') || keys.includes('malformed') ? 'INCOMPLETE_JOB_EVIDENCE' :
      keys.includes('inconsistent') ? 'INCONSISTENT_JOB_EVIDENCE' :
      keys.includes('zero') && keys.includes('failed') ? 'MIXED_ADMISSION_AND_TEST_FAILURE' :
      keys.includes('zero') ? 'NOT_EXECUTED' : keys.includes('failed') ? 'TEST_FAILED' :
      keys.includes('pending') || keys.includes('skipped') ? 'PENDING_OR_INCONCLUSIVE' :
      'STEPFUL_RUN_REPORTED_SUCCESS';
    assert.equal(classifyJobEvidence(complete(keys.map((k,i)=>cases[k](i+1)))).status,
      expected, keys.join(','));
    count++;
  }
  assert.equal(count, 512);
});
