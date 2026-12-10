; Abstract matrix summary: eight job classes represented as one-hot bits.
; Union is bitwise OR; classification is a priority decision over the summary.
; This proves the abstract reducer, not extraction from the JavaScript parser.
; The empty summary is an internal reduction identity, not an empty REST job list.
(set-logic QF_BV)
(declare-const a (_ BitVec 8))
(declare-const b (_ BitVec 8))
(declare-const c (_ BitVec 8))
; bit 0 good, 1 zero, 2 failed, 3 missing, 4 inconsistent,
; bit 5 malformed, 6 skipped, 7 pending.
(define-fun has ((s (_ BitVec 8)) (m (_ BitVec 8))) Bool (distinct (bvand s m) #x00))
; statuses: 0 stepful success, 1 incomplete, 2 inconsistent,
; 3 mixed, 4 not executed, 5 failed, 6 pending.
(define-fun verdict ((s (_ BitVec 8))) (_ BitVec 3)
  (ite (has s #x28) #b001
    (ite (has s #x10) #b010
      (ite (and (has s #x02) (has s #x04)) #b011
        (ite (has s #x02) #b100
          (ite (has s #x04) #b101
            (ite (or (= s #x00) (has s #xc0)) #b110 #b000)))))))
; Associative summary / grouping invariance.
(push) (assert (distinct (bvor (bvor a b) c) (bvor a (bvor b c)))) (check-sat) (pop)
; Order invariance for the verdict.
(push) (assert (distinct (verdict (bvor a b)) (verdict (bvor b a)))) (check-sat) (pop)
; Successful summary iff nonempty all-good.
(push) (assert (distinct (= (verdict a) #b000) (= a #x01))) (check-sat) (pop)
; Missing/malformed always blocks all definitive diagnoses.
(push) (assert (has a #x28)) (assert (distinct (verdict a) #b001)) (check-sat) (pop)
; Contradiction blocks definitive diagnosis when structure complete.
(push) (assert (not (has a #x28))) (assert (has a #x10)) (assert (distinct (verdict a) #b010)) (check-sat) (pop)
; Known zero + failure, complete consistent evidence, must report mixed.
(push) (assert (not (has a #x38))) (assert (has a #x02)) (assert (has a #x04)) (assert (distinct (verdict a) #b011)) (check-sat) (pop)
; No zero evidence means no admission diagnosis, including skipped-only.
(push) (assert (not (has a #x02))) (assert (or (= (verdict a) #b011) (= (verdict a) #b100))) (check-sat) (pop)
; Mutants: zero takes priority over missing; zero takes priority over failure;
; skipped is mistaken for zero; contradiction ignored.
(push) (assert (has a #x02)) (assert (has a #x28)) (assert (distinct (verdict a) #b100)) (check-sat) (pop)
(push) (assert (= a #x06)) (assert (distinct (verdict a) #b100)) (check-sat) (pop)
(push) (assert (= a #x40)) (assert (distinct (verdict a) #b100)) (check-sat) (pop)
(push) (assert (= a #x11)) (assert (distinct (verdict a) #b000)) (check-sat) (pop)
