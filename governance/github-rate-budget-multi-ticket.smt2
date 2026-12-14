; Two unit-cost tickets per installation, atomic transitions, unbounded epochs.
; All external inputs (capacity, epoch and proven-unsent receipts) are assumed authenticated.
; Phase 0 fresh, 1 reserved, 2 charged, 3 refunded; only reset recycles tickets.
(set-logic QF_LIA)
(declare-const cap Int)
(declare-const left Int)
(declare-const epoch Int)
(declare-const observedEpoch Int)
(declare-const newCap Int)
(declare-const p Int)
(declare-const q Int)
(declare-const stopped Bool)
; actions: 0 noop, 1/2 reserve, 3/4 settle, 5/6 refund, 7 stop, 8 reset
(declare-const act Int)
(define-fun liability ((x Int)) Int (ite (or (= x 1) (= x 2)) 1 0))
(define-fun valid ((c Int) (l Int) (e Int) (x Int) (y Int)) Bool
 (and (>= c 0) (>= l 0) (>= e 0) (<= (+ l (liability x) (liability y)) c)
      (<= 0 x) (<= x 3) (<= 0 y) (<= y 3)))
(define-fun freshReceipt () Bool (= observedEpoch epoch))
(define-fun rP () Bool (and (= act 1) (not stopped) freshReceipt (= p 0) (> left 0)))
(define-fun rQ () Bool (and (= act 2) (not stopped) freshReceipt (= q 0) (> left 0)))
(define-fun sP () Bool (and (= act 3) freshReceipt (= p 1)))
(define-fun sQ () Bool (and (= act 4) freshReceipt (= q 1)))
(define-fun fP () Bool (and (= act 5) freshReceipt (= p 1)))
(define-fun fQ () Bool (and (= act 6) freshReceipt (= q 1)))
; Reset only on a newer authenticated epoch, with no outstanding tickets.
; A stop is not cleared by primary-budget reset; secondary admission is separate.
(define-fun reset () Bool (and (= act 8) (> observedEpoch epoch) (>= newCap 0) (distinct p 1) (distinct q 1)))
(define-fun nextCap () Int (ite reset newCap cap))
(define-fun nextEpoch () Int (ite reset observedEpoch epoch))
(define-fun nextLeft () Int (ite reset newCap (+ left (ite (or rP rQ) (- 1) 0) (ite (or fP fQ) 1 0))))
(define-fun nextP () Int (ite reset 0 (ite rP 1 (ite sP 2 (ite fP 3 p)))))
(define-fun nextQ () Int (ite reset 0 (ite rQ 1 (ite sQ 2 (ite fQ 3 q)))))
(define-fun nextStopped () Bool (or stopped (= act 7)))
(assert (and (valid cap left epoch p q) (<= 0 act) (<= act 8)))
; 1: inductive safety, including both reservations in flight.
(push) (assert (not (valid nextCap nextLeft nextEpoch nextP nextQ))) (check-sat) (pop)
; 2: stale or future ticket messages cannot mutate the ledger.
(push) (assert (and (<= 1 act) (<= act 6) (distinct observedEpoch epoch))) (assert (or (distinct nextLeft left) (distinct nextP p) (distinct nextQ q))) (check-sat) (pop)
; 3: rollover cannot erase an unresolved reservation.
(push) (assert (or (= p 1) (= q 1))) (assert reset) (check-sat) (pop)
; 4: budget reset is strictly newer, never a replay.
(push) (assert reset) (assert (<= nextEpoch epoch)) (check-sat) (pop)
; 5: stop is sticky and blocks new spending.
(push) (assert stopped) (assert (or rP rQ (not nextStopped))) (check-sat) (pop)
; 6: unknown/sent outcomes cannot refund credit.
(push) (assert (or sP sQ)) (assert (distinct nextLeft left)) (check-sat) (pop)
; 7: no ticket can be refunded a second time.
(push) (assert (or (and (= act 5) (distinct p 1)) (and (= act 6) (distinct q 1)))) (assert (> nextLeft left)) (check-sat) (pop)
; 8: the other ticket is unchanged by a ticket operation.
(push) (assert (or (and (or (= act 1) (= act 3) (= act 5)) (distinct nextQ q)) (and (or (= act 2) (= act 4) (= act 6)) (distinct nextP p)))) (check-sat) (pop)
; 9: no admission when remaining credit is zero.
(push) (assert (= left 0)) (assert (or rP rQ)) (check-sat) (pop)
; Non-vacuity: second reservation, valid refund, valid rollover, stop.
(push) (assert (and (= cap 2) (= left 1) (= p 1) (= q 0) (= act 2) rQ (= nextLeft 0))) (check-sat) (pop)
(push) (assert (and (= cap 2) (= left 0) (= p 1) (= q 1) (= act 5) fP (= nextLeft 1))) (check-sat) (pop)
(push) (assert (and (= p 2) (= q 3) (= act 8) reset (= nextLeft newCap))) (check-sat) (pop)
(push) (assert (and (not stopped) (= act 7) nextStopped)) (check-sat) (pop)
