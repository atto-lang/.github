; Non-authorizing reference: one unit-cost ticket per installation per epoch.
; Inputs are assumed authenticated; no GitHub calls or credentials. No reset,
; multi-ticket concurrency, secondary-limit timing or production refinement.
(set-logic QF_LIA)
(declare-const capA Int)
(declare-const capB Int)
(declare-const a Int)
(declare-const b Int)
; phase: 0 fresh, 1 reserved, 2 settled/charged, 3 proven unsent.
(declare-const p Int)
(declare-const q Int)
(declare-const stopped Bool)
; action: 0 noop, 1 reserve A, 2 reserve B, 3 refund A, 4 refund B,
; 5 settle A (sent or unknown), 6 settle B (sent or unknown), 7 rate-limit stop.
(declare-const act Int)
(define-fun liability ((phase Int)) Int (ite (or (= phase 1) (= phase 2)) 1 0))
(define-fun valid ((cap Int) (left Int) (phase Int)) Bool
  (and (>= left 0) (<= (+ left (liability phase)) cap) (<= 0 phase) (<= phase 3)))
(define-fun reserveA () Bool (and (= act 1) (not stopped) (= p 0) (> a 0)))
(define-fun reserveB () Bool (and (= act 2) (not stopped) (= q 0) (> b 0)))
(define-fun refundA () Bool (and (= act 3) (= p 1)))
(define-fun refundB () Bool (and (= act 4) (= q 1)))
(define-fun nextA () Int (+ a (ite reserveA (- 1) 0) (ite refundA 1 0)))
(define-fun nextB () Int (+ b (ite reserveB (- 1) 0) (ite refundB 1 0)))
(define-fun nextP () Int (ite reserveA 1 (ite refundA 3 (ite (and (= act 5) (= p 1)) 2 p))))
(define-fun nextQ () Int (ite reserveB 1 (ite refundB 3 (ite (and (= act 6) (= q 1)) 2 q))))
(define-fun nextStopped () Bool (or stopped (= act 7)))
(assert (and (valid capA a p) (valid capB b q) (<= 0 act) (<= act 7)))
; Inductive conservation and nonnegative budgets.
(push) (assert (not (and (valid capA nextA nextP) (valid capB nextB nextQ)))) (check-sat) (pop)
; Each installation is isolated from actions for the other installation.
(push) (assert (or (and (or (= act 1) (= act 3) (= act 5)) (or (distinct b nextB) (distinct q nextQ))) (and (or (= act 2) (= act 4) (= act 6)) (or (distinct a nextA) (distinct p nextP))))) (check-sat) (pop)
; A stopped integration cannot admit another request; stop cannot self-clear.
(push) (assert stopped) (assert (or reserveA reserveB (not nextStopped))) (check-sat) (pop)
; Zero credit cannot be spent even with fresh ticket.
(push) (assert (or (and (= a 0) reserveA) (and (= b 0) reserveB))) (check-sat) (pop)
; Duplicate/stale refund or refund without a reservation cannot increase credit.
(push) (assert (or (and (distinct p 1) (> nextA a)) (and (distinct q 1) (> nextB b)))) (check-sat) (pop)
; Sent/unknown outcomes settle the ticket without returning any budget.
(push) (assert (or (and (= act 5) (= p 1) (or (distinct nextA a) (distinct nextP 2))) (and (= act 6) (= q 1) (or (distinct nextB b) (distinct nextQ 2))))) (check-sat) (pop)
; Legitimate admission, refund, and stop witness: rule set is non-vacuous.
(push) (assert (and (= capA 1) (= a 1) (= p 0) (not stopped) (= act 1) reserveA (= nextA 0))) (check-sat) (pop)
(push) (assert (and (= capB 1) (= b 0) (= q 1) (= act 4) (= nextB 1) (= nextQ 3))) (check-sat) (pop)
(push) (assert (and (not stopped) (= act 7) nextStopped)) (check-sat) (pop)
