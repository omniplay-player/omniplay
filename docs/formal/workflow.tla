------------------------------ MODULE workflow ------------------------------
(* The workflow of this project (FORMAL-WORKFLOW, docs/requirements/formal.md REQ-FML-010..017).
   docs/formal/workflow.md lists what is abstracted away and which script or rule each action is.

   Protocol = "lock-first": tools/lowload.sh as of 2026-12-26 (flock first, then wait for low load).
   Protocol = "load-first": the corrected order (wait without the lock, flock -n, check the load again). *)
EXTENDS Naturals, FiniteSets

CONSTANTS
    PRs,          \* tasks, 1..n in queue order; each becomes 1 PR
    None,         \* "nobody"
    Used,         \* merge:hold was set and removed
    Protocol,     \* "lock-first" or "load-first"
    WaitMax,      \* lowload.sh --wait, in load samples
    HeldMax,      \* load samples a job may fail while it holds nfperf.lock
    CargoSlots, PySlots, HomeSlots,
    MaxReboots

ASSUME /\ Protocol \in {"lock-first", "load-first"}
       /\ HeldMax < WaitMax

Qa == "qa"                           \* a measurement of qa that plays Netflix (--max 4: needs a low load)
Regress == "regress"                 \* the regress of platform-merge (--max 99: any load is fine)
Jobs == {Qa, Regress}
WinLead == "win-lead"                \* plays Netflix on home
LeaseAgents == {Qa, WinLead}

VARIABLES
    stage,     \* [PRs -> queued | work | build | review | passed | merged]
    kind,      \* [PRs -> cargo | py | home | done]  slot type; "done" once the slot is free again
    asleep,    \* tasks whose swe pane is idle in the middle of the work (after a reboot)
    homeLock,  \* holder of the build lock of home
    head,      \* [PRs -> none | stale | ci | green]  PR head after PASS; stale = lacks the latest main
    hold,      \* the PR with merge:hold, None before, Used after lead removed it
    inMain,    \* PRs whose merge commit is in the main tree
    merges,    \* [PRs -> Nat]  merge commits made for the PR
    wk,        \* platform-merge: [pc |-> idle | pick | regress | merge | push, pr |-> PR or None]
    prompts,   \* watchdog prompts to platform-merge in the current 15 min window
    lock,      \* holder of nfperf.lock
    job,       \* [Jobs -> off | queue | heldwait | poll | recheck | run]
    held,      \* failed load samples since the holder took nfperf.lock
    tickets,   \* agents with a Netflix lease ticket
    homePlay,  \* win-lead has a running Netflix playback; qa plays while job[Qa] = "run"
    boots      \* reboots so far

prVars    == <<stage, kind, asleep, homeLock, head, hold, inMain, merges>>
perfVars  == <<lock, job, held>>
leaseVars == <<tickets, homePlay>>
vars == <<prVars, wk, prompts, perfVars, leaseVars, boots>>

Playing == {a \in LeaseAgents : IF a = Qa THEN job[Qa] = "run" ELSE homePlay}
InSlot(k) == {p \in PRs : stage[p] \in {"work", "build"} /\ kind[p] = k}
Slots(k)  == CASE k = "cargo" -> CargoSlots [] k = "py" -> PySlots [] k = "home" -> HomeSlots
\* tools/pr_queue.py ready-to-merge: PASS, CI of the head passed, no merge:hold
Ready     == {p \in PRs : stage[p] = "passed" /\ head[p] \in {"green", "stale"} /\ hold # p}
First(p)  == p \in Ready /\ \A q \in Ready : p <= q      \* the merge order is the number of the PR

Rank(k) == CASE k = "cargo" -> 1 [] k = "py" -> 2 [] k = "home" -> 3

Init ==
    /\ stage = [p \in PRs |-> "queued"]
    /\ kind \in {k \in [PRs -> {"cargo", "py", "home"}] :   \* tasks are alike: 1 order per mix is enough
                    \A p, q \in PRs : p < q => Rank(k[p]) <= Rank(k[q])}
    /\ asleep = {}
    /\ homeLock = None
    /\ head = [p \in PRs |-> "none"]
    /\ hold = None
    /\ inMain = {}
    /\ merges = [p \in PRs |-> 0]
    /\ wk = [pc |-> "idle", pr |-> None]
    /\ prompts = 0
    /\ lock = None
    /\ job = [j \in Jobs |-> "off"]
    /\ held = 0
    /\ tickets = {}
    /\ homePlay = FALSE
    /\ boots = 0

-----------------------------------------------------------------------------
(* Tasks, slots and the build lock of home *)

Dispatch(p) ==
    /\ stage[p] = "queued"
    /\ \A q \in PRs : q < p /\ kind[q] = kind[p] => stage[q] # "queued"    \* the first of the queue
    /\ Cardinality(InSlot(kind[p])) < Slots(kind[p])
    /\ stage' = [stage EXCEPT ![p] = "work"]
    /\ UNCHANGED <<kind, asleep, homeLock, head, hold, inMain, merges, wk, prompts, perfVars, leaseVars, boots>>

HomeBuildStart(p) ==
    /\ stage[p] = "work" /\ kind[p] = "home" /\ homeLock = None
    /\ homeLock' = p
    /\ stage' = [stage EXCEPT ![p] = "build"]
    /\ UNCHANGED <<kind, asleep, head, hold, inMain, merges, wk, prompts, perfVars, leaseVars, boots>>

OpenPR(p) ==
    /\ \/ stage[p] = "work" /\ kind[p] # "home" /\ p \notin asleep /\ UNCHANGED homeLock
       \/ stage[p] = "build" /\ homeLock' = None
    /\ stage' = [stage EXCEPT ![p] = "review"]
    /\ kind' = [kind EXCEPT ![p] = "done"]
    /\ UNCHANGED <<asleep, head, hold, inMain, merges, wk, prompts, perfVars, leaseVars, boots>>

(* PASS. main may have moved since the head was made. The prompt to platform-merge may get lost. *)
ReviewPass(p) ==
    /\ stage[p] = "review"
    /\ stage' = [stage EXCEPT ![p] = "passed"]
    /\ \E h \in {"green", "stale"} : head' = [head EXCEPT ![p] = h]
    /\ \/ UNCHANGED wk
       \/ wk.pc = "idle" /\ wk' = [wk EXCEPT !.pc = "pick"]
    /\ UNCHANGED <<kind, asleep, homeLock, hold, inMain, merges, prompts, perfVars, leaseVars, boots>>

-----------------------------------------------------------------------------
(* PR queue: PASS -> regress -> merge *)

AddHold(p) ==
    /\ hold = None /\ stage[p] = "passed" /\ p \notin inMain
    /\ hold' = p
    /\ UNCHANGED <<stage, kind, asleep, homeLock, head, inMain, merges, wk, prompts, perfVars, leaseVars, boots>>

RemoveHold ==
    /\ hold \in PRs
    /\ hold' = Used
    /\ UNCHANGED <<stage, kind, asleep, homeLock, head, inMain, merges, wk, prompts, perfVars, leaseVars, boots>>

CIFinish(p) ==
    /\ head[p] = "ci"
    /\ head' = [head EXCEPT ![p] = "green"]
    /\ UNCHANGED <<stage, kind, asleep, homeLock, hold, inMain, merges, wk, prompts, perfVars, leaseVars, boots>>

UpdateBranch(p) ==      \* merge main into the PR branch and push it; CI starts again
    /\ wk.pc = "pick" /\ First(p) /\ head[p] = "stale"
    /\ head' = [head EXCEPT ![p] = "ci"]
    /\ UNCHANGED <<stage, kind, asleep, homeLock, hold, inMain, merges, wk, prompts, perfVars, leaseVars, boots>>

PickPR(p) ==            \* only PRs that touch playback, decode or CDM need the regress
    /\ wk.pc = "pick" /\ First(p) /\ head[p] = "green"
    /\ \E next \in {"regress", "merge"} : wk' = [pc |-> next, pr |-> p]
    /\ UNCHANGED <<prVars, prompts, perfVars, leaseVars, boots>>

MergeLocal ==           \* issue.py merge: checks merge:hold, then git merge in the main tree
    /\ wk.pc = "merge"
    /\ IF hold = wk.pr
       THEN wk' = [pc |-> "pick", pr |-> None] /\ UNCHANGED <<inMain, merges>>
       ELSE /\ wk' = [wk EXCEPT !.pc = "push"]
            /\ inMain' = inMain \cup {wk.pr}
            \* a second git merge of the same head is "Already up to date": no new commit
            /\ merges' = [merges EXCEPT ![wk.pr] = IF wk.pr \in inMain THEN @ ELSE @ + 1]
    /\ UNCHANGED <<stage, kind, asleep, homeLock, head, hold, prompts, perfVars, leaseVars, boots>>

PushMain ==             \* GitHub marks the PR merged; the other PRs now lack the latest main
    /\ wk.pc = "push"
    /\ stage' = [stage EXCEPT ![wk.pr] = "merged"]
    /\ head' = [p \in PRs |-> IF p = wk.pr THEN "none"
                              ELSE IF head[p] = "none" THEN "none" ELSE "stale"]
    /\ wk' = [pc |-> "pick", pr |-> None]
    /\ UNCHANGED <<kind, asleep, homeLock, hold, inMain, merges, prompts, perfVars, leaseVars, boots>>

GoIdle ==
    /\ wk.pc = "pick" /\ Ready = {}
    /\ wk' = [wk EXCEPT !.pc = "idle"]
    /\ UNCHANGED <<prVars, prompts, perfVars, leaseVars, boots>>

-----------------------------------------------------------------------------
(* nfperf.lock: tools/lowload.sh. Each load sample of qa is high or low, a free choice in each step.
   A sample of the regress is always low enough (--max 99). *)

SetJob(j, s) == job' = [job EXCEPT ![j] = s]
perfOnly == UNCHANGED <<prVars, prompts, leaseVars, boots>>
FirstWait == IF Protocol = "lock-first" THEN "queue" ELSE "poll"

StartMeasure ==
    /\ job[Qa] = "off" /\ Qa \in tickets
    /\ SetJob(Qa, FirstWait)
    /\ perfOnly /\ UNCHANGED <<lock, held, wk>>

StartRegress ==
    /\ wk.pc = "regress" /\ job[Regress] = "off"
    /\ SetJob(Regress, FirstWait)
    /\ perfOnly /\ UNCHANGED <<lock, held, wk>>

(* lock-first *)
FlockWait(j) ==         \* flock -w returns with the lock
    /\ job[j] = "queue" /\ lock = None
    /\ lock' = j /\ held' = 0 /\ SetJob(j, "heldwait")
    /\ perfOnly /\ UNCHANGED wk

HeldSampleHigh ==       \* one more sample at or above --max; the lock stays taken
    /\ job[Qa] = "heldwait" /\ held < WaitMax
    /\ held' = held + 1
    /\ perfOnly /\ UNCHANGED <<lock, job, wk>>

HeldSampleLow(j) ==
    /\ job[j] = "heldwait"
    /\ SetJob(j, "run") /\ held' = 0
    /\ perfOnly /\ UNCHANGED <<lock, wk>>

HeldGiveUp ==           \* --wait is over: exit code 124
    /\ job[Qa] = "heldwait" /\ held = WaitMax
    /\ lock' = None /\ held' = 0 /\ SetJob(Qa, "off")
    /\ perfOnly /\ UNCHANGED wk

(* load-first *)
TryLock(j) ==           \* low sample, then flock -n. A high sample or a busy lock changes nothing.
    /\ job[j] = "poll" /\ lock = None
    /\ lock' = j /\ held' = 0 /\ SetJob(j, "recheck")
    /\ perfOnly /\ UNCHANGED wk

Recheck(j) ==           \* one load sample with the lock; high: release the lock and poll again
    /\ job[j] = "recheck"
    /\ \/ SetJob(j, "run") /\ UNCHANGED lock
       \/ j = Qa /\ SetJob(j, "poll") /\ lock' = None
    /\ perfOnly /\ UNCHANGED <<held, wk>>

(* both *)
WaitGiveUp ==           \* --wait is over while qa does not hold the lock: exit code 124
    /\ job[Qa] \in {"queue", "poll"}
    /\ SetJob(Qa, "off")
    /\ perfOnly /\ UNCHANGED <<lock, held, wk>>

JobEnd(j) ==
    /\ job[j] = "run"
    /\ lock' = None /\ SetJob(j, "off")
    /\ wk' = IF j = Regress THEN [wk EXCEPT !.pc = "merge"] ELSE wk
    /\ perfOnly /\ UNCHANGED held

GetLock(j) == FlockWait(j) \/ TryLock(j)
JobStep(j) == \/ GetLock(j) \/ HeldSampleLow(j) \/ Recheck(j) \/ JobEnd(j)
              \/ j = Qa /\ (HeldSampleHigh \/ HeldGiveUp \/ WaitGiveUp)

-----------------------------------------------------------------------------
(* Netflix lease: tools/nflease.py *)

Grant(a) ==             \* one state file for both machines, read and written under account.lock
    /\ tickets = {}
    /\ tickets' = {a}
    /\ UNCHANGED <<prVars, wk, prompts, perfVars, homePlay, boots>>

HomePlayStart ==
    /\ WinLead \in tickets /\ ~homePlay
    /\ homePlay' = TRUE
    /\ UNCHANGED <<prVars, wk, prompts, perfVars, tickets, boots>>

HomePlayEnd ==
    /\ homePlay
    /\ homePlay' = FALSE
    /\ UNCHANGED <<prVars, wk, prompts, perfVars, tickets, boots>>

ReturnLease(a) ==       \* the holder returns the ticket after its playback or measurement ended
    /\ a \in tickets
    /\ IF a = Qa THEN job[Qa] = "off" ELSE ~homePlay
    /\ tickets' = tickets \ {a}
    /\ UNCHANGED <<prVars, wk, prompts, perfVars, homePlay, boots>>

-----------------------------------------------------------------------------
(* Watchdog (tools/patrol.py --act) and reboot *)

WatchdogMerge ==
    /\ Ready # {} /\ wk.pc = "idle" /\ prompts = 0
    /\ wk' = [wk EXCEPT !.pc = "pick"]
    /\ prompts' = prompts + 1
    /\ UNCHANGED <<prVars, perfVars, leaseVars, boots>>

WatchdogResume(p) ==
    /\ p \in asleep
    /\ asleep' = asleep \ {p}
    /\ UNCHANGED <<stage, kind, homeLock, head, hold, inMain, merges, wk, prompts, perfVars, leaseVars, boots>>

WindowEnd ==            \* 15 min cooldown over
    /\ prompts > 0
    /\ prompts' = 0
    /\ UNCHANGED <<prVars, wk, perfVars, leaseVars, boots>>

(* This machine reboots. Every local process ends, so the kernel drops its flock. Files stay: the main
   tree, the lease ticket, the watchdog state. GitHub and home do not change. Panes come back idle. *)
Reboot ==
    /\ boots < MaxReboots
    /\ boots' = boots + 1
    /\ lock' = None /\ held' = 0
    /\ job' = [j \in Jobs |-> "off"]
    /\ wk' = [pc |-> "idle", pr |-> None]
    /\ asleep' = {p \in PRs : stage[p] = "work" /\ kind[p] # "home"}
    /\ UNCHANGED <<stage, kind, homeLock, head, hold, inMain, merges, prompts, leaseVars>>

-----------------------------------------------------------------------------
WorkerStep == \/ \E p \in PRs : UpdateBranch(p) \/ PickPR(p)
              \/ StartRegress \/ MergeLocal \/ PushMain \/ GoIdle
AuthorStep(p) == Dispatch(p) \/ HomeBuildStart(p) \/ OpenPR(p) \/ ReviewPass(p)
LeaseStep(a) == ReturnLease(a) \/ (a = WinLead /\ HomePlayEnd)

(* The way of a task from the queue to the merge. A behavior has only finitely many of these steps,
   so 1 fairness assumption for all of them is enough: they go on until none is possible. *)
Progress == \/ \E p \in PRs : AuthorStep(p) \/ CIFinish(p) \/ WatchdogResume(p)
            \/ RemoveHold \/ WorkerStep \/ WatchdogMerge \/ WindowEnd \/ JobStep(Regress)

(* What must get done. *)
Duty == Progress \/ JobStep(Qa) \/ \E a \in LeaseAgents : LeaseStep(a)

(* What may happen or not: no fairness. *)
Optional == \/ \E p \in PRs : AddHold(p)
            \/ \E a \in LeaseAgents : Grant(a)
            \/ StartMeasure \/ HomePlayStart \/ Reboot

Next == Duty \/ Optional

Fairness ==
    /\ WF_vars(Progress)
    /\ WF_vars(JobStep(Qa))
    /\ SF_vars(GetLock(Regress))      \* the regress does not lose every race for a free lock

Spec == Init /\ [][Next]_vars /\ Fairness

-----------------------------------------------------------------------------
(* Properties *)

TypeOK ==
    /\ stage \in [PRs -> {"queued", "work", "build", "review", "passed", "merged"}]
    /\ kind \in [PRs -> {"cargo", "py", "home", "done"}]
    /\ asleep \subseteq PRs
    /\ homeLock \in PRs \cup {None}
    /\ head \in [PRs -> {"none", "stale", "ci", "green"}]
    /\ hold \in PRs \cup {None, Used}
    /\ inMain \subseteq PRs
    /\ merges \in [PRs -> Nat]
    /\ wk \in [pc : {"idle", "pick", "regress", "merge", "push"}, pr : PRs \cup {None}]
    /\ prompts \in Nat
    /\ lock \in Jobs \cup {None}
    /\ job \in [Jobs -> {"off", "queue", "heldwait", "poll", "recheck", "run"}]
    /\ held \in 0..WaitMax
    /\ tickets \subseteq LeaseAgents /\ homePlay \in BOOLEAN
    /\ boots \in 0..MaxReboots

(* REQ-FML-010. An Optional step (Grant) is often possible, so the deadlock check of TLC alone is weak.
   This invariant is stronger: a Duty step is possible, or the state is a normal end (Finished). *)
Finished ==
    /\ \A p \in PRs : stage[p] = "merged"
    /\ wk.pc = "idle"
    /\ \A j \in Jobs : job[j] = "off"
    /\ tickets = {}
    /\ prompts = 0
NoDeadlock == Finished \/ ENABLED <<Duty>>_vars

(* REQ-FML-011 *)
HeldWaitBounded == held <= HeldMax
(* REQ-FML-011, REQ-FML-017: the case of 2026-12-25 *)
RegressNotBlocked == ~(job[Regress] = "queue" /\ held > HeldMax)

(* REQ-FML-012 *)
(* A PR leaves "passed" only for "merged" and there it stays. So "from some time on, no PR is in passed"
   means: each PR with a PASS gets merged. TLC checks this form faster than 1 leads-to per PR. *)
PassMerges == <>[](\A p \in PRs : stage[p] # "passed")

(* REQ-FML-013 *)
MergeOnce == \A p \in PRs : merges[p] <= 1 /\ (stage[p] = "merged" => merges[p] = 1)

(* REQ-FML-014 *)
OneLease == Cardinality(tickets) <= 1 /\ Playing \subseteq tickets

(* REQ-FML-015 *)
SlotLimits ==
    /\ Cardinality(InSlot("cargo")) <= CargoSlots
    /\ Cardinality(InSlot("py")) <= PySlots
    /\ Cardinality(InSlot("home")) <= HomeSlots
    /\ Cardinality({p \in PRs : stage[p] = "build"}) <= 1
    /\ \A p \in PRs : stage[p] = "build" <=> homeLock = p

(* REQ-FML-016 *)
LockHolderAlive == \A j \in Jobs : lock = j <=> job[j] \in {"heldwait", "recheck", "run"}
PromptOnce == prompts <= 1
PromptOnlyIdle ==
    [][ /\ prompts' > prompts => wk.pc = "idle"
        /\ \A p \in PRs : p \in asleep /\ p \notin asleep' => stage[p] = "work" ]_vars
RebootRecovers == <>[](boots > 0 => \A p \in PRs : stage[p] = "merged")
=============================================================================
