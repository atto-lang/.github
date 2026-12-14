//! In-memory reference for the two-ticket SMT model. Not a GitHub client.
//! Inputs must be authenticated by a future adapter. No credential handling,
//! HTTP, distributed persistence, or automatic clearing of a rate-limit stop.
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Phase { Fresh, Reserved, Charged, Refunded }

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
struct State {
  scope: u64,
  epoch: u64,
  capacity: u64,
  remaining: u64,
  tickets: [Phase; 2],
  stopped: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Event {
  Reserve { scope: u64, epoch: u64, ticket: usize },
  Charge { scope: u64, epoch: u64, ticket: usize },
  ProvenUnsent { scope: u64, epoch: u64, ticket: usize },
  Stop { scope: u64 },
  Reset { scope: u64, epoch: u64, capacity: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Denial { WrongScope, WrongEpoch, InvalidTicket, WrongPhase, Stopped, Empty, Outstanding, Overflow, Poisoned }

impl State {
  fn new(scope: u64, epoch: u64, capacity: u64) -> Result<Self, Denial> {
    if scope == 0 { return Err(Denial::WrongScope); }
    Ok(Self { scope, epoch, capacity, remaining: capacity, tickets: [Phase::Fresh; 2], stopped: false })
  }

  // A rejected transition leaves every field unchanged.
  fn apply(&mut self, event: Event) -> Result<(), Denial> {
    let scope = match event {
      Event::Reserve {scope,..} | Event::Charge {scope,..} |
      Event::ProvenUnsent {scope,..} | Event::Stop {scope} |
      Event::Reset {scope,..} => scope,
    };
    if scope != self.scope { return Err(Denial::WrongScope); }
    match event {
      Event::Stop {..} => { self.stopped = true; }
      Event::Reset {epoch, capacity,..} => {
        if epoch <= self.epoch { return Err(Denial::WrongEpoch); }
        if self.tickets.contains(&Phase::Reserved) { return Err(Denial::Outstanding); }
        self.epoch = epoch;
        self.capacity = capacity;
        self.remaining = capacity;
        self.tickets = [Phase::Fresh; 2];
        // Primary epoch rollover never clears the secondary admission stop.
      }
      Event::Reserve {epoch,ticket,..} => {
        if epoch != self.epoch { return Err(Denial::WrongEpoch); }
        if self.tickets.get(ticket) != Some(&Phase::Fresh) {
          return Err(if ticket >= self.tickets.len() { Denial::InvalidTicket } else { Denial::WrongPhase });
        }
        if self.stopped { return Err(Denial::Stopped); }
        let next = self.remaining.checked_sub(1).ok_or(Denial::Empty)?;
        self.remaining = next;
        self.tickets[ticket] = Phase::Reserved;
      }
      Event::Charge {epoch,ticket,..} | Event::ProvenUnsent {epoch,ticket,..} => {
        if epoch != self.epoch { return Err(Denial::WrongEpoch); }
        if self.tickets.get(ticket) != Some(&Phase::Reserved) {
          return Err(if ticket >= self.tickets.len() { Denial::InvalidTicket } else { Denial::WrongPhase });
        }
        if matches!(event, Event::ProvenUnsent {..}) {
          let next = self.remaining.checked_add(1).filter(|n| *n <= self.capacity).ok_or(Denial::Overflow)?;
          self.remaining = next;
          self.tickets[ticket] = Phase::Refunded;
        } else {
          // Unknown or sent outcomes retain the debit.
          self.tickets[ticket] = Phase::Charged;
        }
      }
    }
    Ok(())
  }
}

struct Ledger(Mutex<State>);
impl Ledger {
  fn new(scope: u64, epoch: u64, capacity: u64) -> Result<Self, Denial> {
    Ok(Self(Mutex::new(State::new(scope,epoch,capacity)?)))
  }
  fn apply(&self, event: Event) -> Result<(), Denial> {
    self.0.lock().map_err(|_| Denial::Poisoned)?.apply(event)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::collections::{HashSet, VecDeque};
  use std::sync::{Arc, Barrier};

  // Separate transition relation: computes admission and expected post-state
  // from immutable input, without calling the implementation's helpers.
  fn oracle(s: State, e: Event) -> Option<State> {
    use Event::*;
    use Phase::*;
    let mut n = s;
    match e {
      Reserve {scope,epoch,ticket}
        if scope == s.scope && epoch == s.epoch && ticket < 2 &&
           s.tickets[ticket] == Fresh && !s.stopped && s.remaining > 0 =>
        { n.tickets[ticket] = Reserved; n.remaining -= 1; }
      Charge {scope,epoch,ticket}
        if scope == s.scope && epoch == s.epoch && ticket < 2 && s.tickets[ticket] == Reserved =>
        { n.tickets[ticket] = Charged; }
      ProvenUnsent {scope,epoch,ticket}
        if scope == s.scope && epoch == s.epoch && ticket < 2 && s.tickets[ticket] == Reserved =>
        { n.tickets[ticket] = Refunded; n.remaining += 1; }
      Stop {scope} if scope == s.scope => n.stopped = true,
      Reset {scope,epoch,capacity}
        if scope == s.scope && epoch > s.epoch &&
           s.tickets.iter().all(|p| *p != Reserved) =>
        { n.epoch = epoch; n.capacity = capacity; n.remaining = capacity; n.tickets = [Fresh;2]; }
      _ => return None,
    }
    Some(n)
  }

  fn invariant(s: State) {
    let liability = s.tickets.iter().filter(|p| matches!(**p, Phase::Reserved | Phase::Charged)).count() as u128;
    assert_eq!(s.remaining as u128 + liability, s.capacity as u128);
  }

  #[test]
  fn exhaustive_bounded_differential() {
    let mut seen = HashSet::new();
    let mut queue = VecDeque::new();
    let mut events = Vec::new();
    for scope in [1,2] {
      events.push(Event::Stop {scope});
      for epoch in 0..=2 {
        for capacity in 0..=3 { events.push(Event::Reset {scope,epoch,capacity}); }
        for ticket in 0..=2 {
          events.extend([Event::Reserve {scope,epoch,ticket}, Event::Charge {scope,epoch,ticket}, Event::ProvenUnsent {scope,epoch,ticket}]);
        }
      }
    }
    for capacity in 0..=3 {
      let s = State::new(1,0,capacity).unwrap();
      seen.insert(s); queue.push_back(s);
    }
    let mut edges = 0;
    let mut admitted = 0;
    let mut two_in_flight = false;
    while let Some(s) = queue.pop_front() {
      invariant(s);
      two_in_flight |= s.tickets == [Phase::Reserved;2];
      for &event in &events {
        let mut actual = s;
        let result = actual.apply(event);
        let expected = oracle(s,event);
        assert_eq!(result.is_ok(),expected.is_some(),"{s:?} {event:?}");
        assert_eq!(actual,expected.unwrap_or(s),"{s:?} {event:?}");
        invariant(actual);
        edges += 1;
        admitted += usize::from(result.is_ok());
        if seen.insert(actual) { queue.push_back(actual); }
      }
    }
    assert!(two_in_flight);
    assert!(seen.len() > 100 && admitted > 100 && edges > 10_000);
    println!("RATE_LEDGER_DIFFERENTIAL states={} edges={} admitted={}",seen.len(),edges,admitted);
  }

  #[test]
  fn racing_reservations_do_not_overspend() {
    let ledger = Arc::new(Ledger::new(9,7,1).unwrap());
    let gate = Arc::new(Barrier::new(16));
    let workers: Vec<_> = (0..16).map(|i| {
      let ledger = Arc::clone(&ledger);
      let gate = Arc::clone(&gate);
      std::thread::spawn(move || {
        gate.wait();
        ledger.apply(Event::Reserve {scope:9,epoch:7,ticket:i%2}).is_ok()
      })
    }).collect();
    assert_eq!(workers.into_iter().map(|w| usize::from(w.join().unwrap())).sum::<usize>(),1);
    let s = *ledger.0.lock().unwrap();
    assert_eq!(s.remaining,0);
    invariant(s);
  }

  #[test]
  fn u64_boundaries_and_sticky_stop() {
    let ledger = Ledger::new(1,u64::MAX-1,u64::MAX).unwrap();
    assert_eq!(ledger.apply(Event::Reserve {scope:1,epoch:u64::MAX-1,ticket:0}),Ok(()));
    assert_eq!(ledger.apply(Event::ProvenUnsent {scope:1,epoch:u64::MAX-1,ticket:0}),Ok(()));
    assert!(ledger.apply(Event::ProvenUnsent {scope:1,epoch:u64::MAX-1,ticket:0}).is_err());
    assert_eq!(ledger.apply(Event::Stop {scope:1}),Ok(()));
    assert_eq!(ledger.apply(Event::Reset {scope:1,epoch:u64::MAX,capacity:u64::MAX}),Ok(()));
    assert_eq!(ledger.apply(Event::Reserve {scope:1,epoch:u64::MAX,ticket:1}),Err(Denial::Stopped));
    assert_eq!(ledger.apply(Event::Reset {scope:1,epoch:0,capacity:0}),Err(Denial::WrongEpoch));
    invariant(*ledger.0.lock().unwrap());
  }

  #[test]
  fn poisoned_mutex_fails_closed() {
    let ledger = Arc::new(Ledger::new(1,1,1).unwrap());
    let other = Arc::clone(&ledger);
    assert!(std::thread::spawn(move || {
      let _guard = other.0.lock().unwrap();
      panic!("intentional poison");
    }).join().is_err());
    assert_eq!(ledger.apply(Event::Reserve {scope:1,epoch:1,ticket:0}),Err(Denial::Poisoned));
  }
}
