------------------------------- MODULE player -------------------------------
(* The player (FORMAL-PLAYER, docs/requirements/formal.md REQ-FML-040..044).
   docs/formal/player.md lists what is abstracted away and which function each action is.

   3 parts that share no state: the next pages of a YouTube card list ("feed"), the resume position
   of a YouTube video ("resume"), and the playback with its keys, window and Netflix lease ("play").
   Init picks 1 part, so TLC adds their states up instead of multiplying them. *)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    None,
    (* feed *)
    Chip,          \* the token of a filter chip (REQ-YT-130)
    Tokens,        \* continuation tokens of the card list
    MaxLoads,      \* loads of the list (the first one and F5)
    MaxEmpty,      \* next pages without a card, in a row, that end the list
    TokenFrom,     \* "grid": the token next to the cards. "last": the last token of the answer
    SentCheck,     \* "all": a token that was answered is not sent again. "previous": only not twice in a row
    (* resume *)
    MaxPos,        \* length of the video; positions are 0..MaxPos
    MaxOpens,      \* watch pages opened
    ResumeFrom,    \* "service" or "local" (a position that the player remembers)
    (* play *)
    MaxRuns, MaxPlays,
    YtEsc,         \* "stay": Esc never ends a YouTube play. "back": it does, as for Netflix
    ReleaseFirst,  \* TRUE: the page comes back after the release of the license
    ReturnCheck    \* TRUE: the lease is returned only after the program ended

ASSUME /\ TokenFrom \in {"grid", "last"} /\ SentCheck \in {"all", "previous"}
       /\ ResumeFrom \in {"service", "local"} /\ YtEsc \in {"stay", "back"}
       /\ ReleaseFirst \in BOOLEAN /\ ReturnCheck \in BOOLEAN

VARIABLES
    part,      \* "feed", "resume" or "play"; never changes
    feed,      \* the state of a card list (SecState), and what the service sent
    res,       \* the watch page of a YouTube video
    mode,      \* off | browse | starting | playing | postplay | error | closing
    after,     \* closing: what comes then: back | next | quit
    svc,       \* the service of this run of the program: netflix (also Disney+) or youtube
    view,      \* the page of the browse window: home | details | watch
    direct,    \* a play from the home; its details page exists but is not shown
    origin,    \* the page the play started from
    typing,    \* a text field has the focus
    menu,      \* a menu or panel of the player is open
    lic,       \* the engine of this play holds a license
    pend,      \* the thread of a cancelled start or of an expired play: none | run | lic
    win,       \* the window: st, size of the normal state, rest = the state under fullscreen
    pre,       \* the window before the last fullscreen toggle; None after any other change
    mem,       \* settings.json: the remembered state of the browse and of the player screen
    lease,     \* qa holds the Netflix lease
    runs, plays

playVars == <<mode, after, svc, view, direct, origin, typing, menu, lic, pend, win, pre, mem, lease, runs, plays>>
vars == <<part, feed, res, playVars>>

-----------------------------------------------------------------------------
(* Part "feed": src/browse_youtube.rs SecState, src/youtube_catalog.rs grid_token *)

NoFeed == [rev |-> 0, load |-> "none", next |-> None, more |-> FALSE, failed |-> FALSE, empty |-> 0,
           stop |-> FALSE, cards |-> FALSE, added |-> <<>>, answered |-> <<>>, given |-> <<>>, real |-> None,
           inflight |-> {}]
(* added:    the pages whose cards are in the list, each named by the token that asked for it (None: the first)
   answered: the tokens that got an answer, in order
   given:    the card tokens of the answers, in order
   real:     the card token of the last answer
   inflight: requests without an answer yet, [rev, tok] *)

Load ==                 \* the page is opened, or F5: a new state with a new rev
    /\ feed.rev < MaxLoads
    /\ feed' = [NoFeed EXCEPT !.rev = feed.rev + 1, !.load = "loading",
                              !.inflight = feed.inflight \cup {[rev |-> feed.rev + 1, tok |-> None]}]

AskMore ==              \* the end of the list is near
    /\ feed.load = "ready" /\ feed.next # None /\ ~feed.more /\ ~feed.failed
    /\ feed' = [feed EXCEPT !.more = TRUE, !.inflight = @ \cup {[rev |-> feed.rev, tok |-> feed.next]}]

RetryMore ==            \* F5 after a failed next page: the same token, it had no answer
    /\ feed.failed
    /\ feed' = [feed EXCEPT !.more = TRUE, !.failed = FALSE,
                            !.inflight = @ \cup {[rev |-> feed.rev, tok |-> feed.next]}]

(* The token the program reads from an answer with the card token t. The chips are in the first
   answer only. The keys of an object are sorted, so the header with the chips is after the cards. *)
Read(t, first) == IF TokenFrom = "last" /\ first THEN Chip ELSE t

AnswerOk(q, cards, t) ==
    LET first == q.tok = None
        tok == Read(t, first)
        empty == IF cards \/ first THEN 0 ELSE feed.empty + 1
        used == IF SentCheck = "all" THEN {feed.answered[i] : i \in 1..Len(feed.answered)} \cup {q.tok} ELSE {q.tok}
        stop == tok # None /\ ~first /\ (tok \in used \/ empty >= MaxEmpty)
    IN  /\ q \in feed.inflight
        /\ IF q.rev # feed.rev
           THEN feed' = [feed EXCEPT !.inflight = @ \ {q}]      \* an answer of the state before F5: dropped
           ELSE feed' = [feed EXCEPT !.inflight = @ \ {q}, !.load = "ready", !.more = FALSE,
                             !.next = IF stop THEN None ELSE tok, !.stop = stop, !.empty = empty,
                             !.cards = @ \/ cards, !.added = Append(@, q.tok), !.real = t,
                             !.answered = IF first THEN @ ELSE Append(@, q.tok),
                             !.given = Append(@, t)]

AnswerFailed(q) ==
    /\ q \in feed.inflight
    /\ feed' = [feed EXCEPT !.inflight = @ \ {q},
                    !.load = IF q.rev = feed.rev /\ q.tok = None THEN "failed" ELSE @,
                    !.more = IF q.rev = feed.rev THEN FALSE ELSE @,
                    !.failed = IF q.rev = feed.rev /\ q.tok # None THEN TRUE ELSE @]

FeedNext ==
    /\ part = "feed"
    /\ \/ Load \/ AskMore \/ RetryMore
       \/ \E q \in feed.inflight : \/ AnswerFailed(q)
                                   \/ \E c \in BOOLEAN, t \in Tokens \cup {None} : AnswerOk(q, c, t)
    /\ UNCHANGED <<part, res, playVars>>

-----------------------------------------------------------------------------
(* Part "resume": src/browse_youtube_watch.rs Watch *)

Positions == 0..MaxPos
NoCard == [resume |-> None, known |-> FALSE]
NoPage == [open |-> FALSE, playing |-> FALSE, card |-> NoCard, pos |-> 0, start |-> 0, via |-> "page",
           stopped |-> None, local |-> 0, opens |-> 0]
(* card:    startTimeSeconds of the card, and whether its length is known
   pos:     the position of the watch page; start: where the last play started, and via what
   stopped: where the last play of this watch page stopped, None before one ended
   local:   where the last play of any page stopped; the program must not use it *)

(* resume_start: a position within 1 of the end, or a video without a length, starts at 0 *)
ResumeStart(c) == IF c.resume # None /\ c.known /\ c.resume < MaxPos THEN c.resume ELSE 0

OpenPage(c, pos) ==
    /\ res.opens < MaxOpens
    /\ res' = [res EXCEPT !.open = TRUE, !.playing = FALSE, !.card = c, !.pos = pos, !.stopped = None, !.opens = @ + 1]
OpenCard(c) ==
    /\ ~res.playing
    /\ OpenPage(c, IF ResumeFrom = "service" \/ ResumeStart(c) # 0 THEN ResumeStart(c) ELSE res.local)
PlayPage ==
    /\ res.open /\ ~res.playing
    /\ res' = [res EXCEPT !.playing = TRUE, !.start = res.pos, !.via = "page"]
PlayChapter(p) ==       \* the start of a chapter comes from the service too
    /\ res.open /\ ~res.playing
    /\ res' = [res EXCEPT !.playing = TRUE, !.start = p, !.pos = p, !.via = "chapter"]
PlayId ==               \* yt-play <id>: no card, no watch page
    /\ ~res.open /\ ~res.playing /\ res.opens < MaxOpens
    /\ res' = [res EXCEPT !.playing = TRUE, !.card = NoCard, !.start = 0, !.via = "id", !.opens = @ + 1]
StopPlay(p) ==
    /\ res.playing
    /\ res' = [res EXCEPT !.playing = FALSE, !.local = p,
                          !.pos = IF res.open THEN p ELSE @, !.stopped = IF res.open THEN p ELSE @]
NextVideo ==            \* the playlist goes on, or Shift+N, Shift+P: a new page that plays at once
    /\ res.open /\ res.playing /\ res.opens < MaxOpens
    /\ \E c \in {NoCard} \cup [resume : Positions, known : BOOLEAN] :
          res' = [res EXCEPT !.card = c, !.pos = ResumeStart(c), !.start = ResumeStart(c), !.via = "page",
                             !.stopped = None, !.opens = @ + 1]
LeavePage ==
    /\ res.open /\ ~res.playing
    /\ res' = [res EXCEPT !.open = FALSE, !.card = NoCard, !.pos = 0, !.stopped = None]

ResumeNext ==
    /\ part = "resume"
    /\ \/ \E c \in {NoCard} \cup [resume : Positions, known : BOOLEAN] : OpenCard(c)
       \/ PlayPage \/ PlayId \/ NextVideo \/ LeavePage
       \/ \E p \in Positions : PlayChapter(p) \/ StopPlay(p)
    /\ UNCHANGED <<part, feed, playVars>>

-----------------------------------------------------------------------------
(* Part "play": the window. src/window_state.rs *)

Sizes == {1, 2}
Screens == [st : {"normal", "max", "full"}, size : Sizes]
Windows == [st : {"normal", "max", "full"}, size : Sizes, rest : {"normal", "max"}]
Playing == {"starting", "playing", "postplay", "error", "closing"}      \* the player screen is shown

(* apply: what the window becomes when the program asks for screen s *)
Applied(s) ==
    CASE s.st = "full"   -> [win EXCEPT !.st = "full", !.rest = IF win.st = "full" THEN win.rest ELSE win.st]
      [] s.st = "max"    -> [win EXCEPT !.st = "max", !.rest = "normal"]
      [] s.st = "normal" -> [st |-> "normal", size |-> s.size, rest |-> "normal"]

(* WindowState::open_with; None: leave the window as it is *)
PlayerScreen ==
    LET base == IF mem.player = None THEN mem.browse ELSE mem.player
    IN  IF svc = "youtube"
        THEN [base EXCEPT !.st = IF mem.player # None /\ mem.player.st = "max" THEN "max" ELSE "normal"]
        ELSE mem.player

ToPlayer == win' = (IF PlayerScreen = None THEN win ELSE Applied(PlayerScreen)) /\ pre' = None
ToBrowse == win' = Applied(mem.browse) /\ pre' = None
KeepWindow == UNCHANGED <<win, pre>>

(* Tracker::observe: the user changed the window to w *)
Record(w) ==
    LET of(old) == [st |-> w.st, size |-> IF w.st = "normal" THEN w.size ELSE old.size]
        old == IF mem.player = None THEN mem.browse ELSE mem.player
    IN  CASE mode = "browse" -> [mem EXCEPT !.browse = of(mem.browse)]
          [] mode # "browse" /\ svc = "netflix" -> [mem EXCEPT !.player = of(old)]
          [] mode # "browse" /\ svc = "youtube" ->
                 IF win.st = "full" \/ w.st = "full" THEN mem
                 ELSE [mem EXCEPT !.player = IF old.st = "full" THEN [of(old) EXCEPT !.st = "full"] ELSE of(old)]

Toggled == IF win.st = "full" THEN [win EXCEPT !.st = win.rest, !.rest = "normal"]
           ELSE [win EXCEPT !.st = "full", !.rest = win.st]
Toggle == win' = Toggled /\ pre' = win /\ mem' = Record(Toggled)

(* The user drags the border, or maximizes and restores. Not in fullscreen. *)
ChangeWindow ==
    /\ mode \in {"browse", "playing"} /\ win.st # "full"
    /\ \E w \in [st : {"normal", "max"}, size : Sizes, rest : {"normal"}] :
          /\ w # win /\ (w.st = "max" => w.size = win.size)
          /\ win' = w /\ mem' = Record(w)
    /\ pre' = None
    /\ UNCHANGED <<mode, after, svc, view, direct, origin, typing, menu, lic, pend, lease, runs, plays>>

-----------------------------------------------------------------------------
(* Part "play": the program and the browse window. src/browse.rs *)

same == UNCHANGED <<svc, lease, runs>>

StartApp(s) ==          \* Netflix: nflease.py run, only with the lease. YouTube needs none.
    /\ mode = "off" /\ runs < MaxRuns
    /\ s = "netflix" => lease
    /\ mode' = "browse" /\ svc' = s /\ runs' = runs + 1 /\ plays' = 0
    /\ view' = "home" /\ direct' = FALSE /\ origin' = "home" /\ typing' = FALSE /\ menu' = FALSE
    /\ ToBrowse
    /\ UNCHANGED <<after, lic, pend, mem, lease>>

(* The details page of a title, the watch page of a video, and back *)
ChangeView ==
    /\ mode = "browse" /\ ~typing
    /\ view' = IF view # "home" THEN "home" ELSE IF svc = "youtube" THEN "watch" ELSE "details"
    /\ UNCHANGED <<mode, after, direct, origin, typing, menu, lic, pend, win, pre, mem, plays>> /\ same

Focus ==                \* a text field gets or loses the focus: the search, the subtitle search
    /\ mode \in {"browse", "playing"}
    /\ typing' = ~typing
    /\ UNCHANGED <<mode, after, view, direct, origin, menu, lic, pend, win, pre, mem, plays>> /\ same

ToggleBrowse ==         \* F, or the window manager
    /\ mode = "browse" /\ ~typing
    /\ Toggle
    /\ UNCHANGED <<mode, after, view, direct, origin, typing, menu, lic, pend, plays>> /\ same

BrowseQ ==              \* typing: a letter
    /\ mode = "browse"
    /\ IF typing THEN UNCHANGED <<mode, after>> ELSE mode' = "closing" /\ after' = "quit"
    /\ UNCHANGED <<view, direct, origin, typing, menu, lic, pend, win, pre, mem, plays>> /\ same

PlayStart ==
    /\ mode = "browse" /\ plays < MaxPlays /\ ~typing
    /\ \/ view # "home" /\ UNCHANGED <<view, direct>>
       \/ view = "home" /\ svc = "netflix" /\ view' = "details" /\ direct' = TRUE    \* a direct play
    /\ origin' = view /\ mode' = "starting" /\ plays' = plays + 1
    /\ ToPlayer
    /\ UNCHANGED <<after, typing, menu, lic, pend, mem>> /\ same

(* after_play: the page of a direct play is dropped *)
BackView == view' = (IF direct THEN "home" ELSE view) /\ direct' = FALSE

-----------------------------------------------------------------------------
(* Part "play": the start on its own thread *)

GetLicense ==           \* only after the thread before has ended (Mode::Waiting, retry_work)
    /\ mode = "starting" /\ svc = "netflix" /\ ~lic /\ pend = "none"
    /\ lic' = TRUE
    /\ UNCHANGED <<mode, after, view, direct, origin, typing, menu, pend, win, pre, mem, plays>> /\ same

StartOk ==
    /\ mode = "starting" /\ pend = "none" /\ (svc = "netflix" => lic)
    /\ mode' = "playing" /\ menu' = FALSE /\ typing' = FALSE
    /\ UNCHANGED <<after, view, direct, origin, lic, pend, win, pre, mem, plays>> /\ same

StartFail ==            \* a message on the page, or the error screen of the player (E123)
    /\ mode = "starting" /\ pend = "none" /\ ~lic
    /\ \/ mode' = "browse" /\ BackView /\ ToBrowse
       \/ mode' = "error" /\ UNCHANGED <<view, direct>> /\ KeepWindow
    /\ UNCHANGED <<after, origin, typing, menu, lic, pend, mem, plays>> /\ same

(* The thread of the cancelled start goes on, perhaps to a license, which it releases itself *)
DropStart == pend' = (IF pend # "none" THEN pend ELSE IF lic THEN "lic" ELSE "run") /\ lic' = FALSE

StartEsc ==
    /\ mode = "starting"
    /\ mode' = "browse" /\ DropStart /\ BackView /\ ToBrowse
    /\ UNCHANGED <<after, origin, typing, menu, mem, plays>> /\ same

PendStep ==
    /\ \/ pend = "run" /\ svc = "netflix" /\ pend' = "lic"
       \/ pend # "none" /\ pend' = "none"
    /\ UNCHANGED <<mode, after, view, direct, origin, typing, menu, lic, win, pre, mem, plays>> /\ same

-----------------------------------------------------------------------------
(* Part "play": the player. src/ui.rs, src/player_keys.rs, src/player_menu.rs *)

Close(a) == mode' = "closing" /\ after' = a
Shown == mode \in {"playing", "error"}
noChange == UNCHANGED playVars

PlayF ==
    /\ mode = "playing" /\ ~typing
    /\ Toggle
    /\ UNCHANGED <<mode, after, view, direct, origin, typing, menu, lic, pend, plays>> /\ same

OpenMenu ==
    /\ mode = "playing" /\ ~typing /\ ~menu
    /\ menu' = TRUE
    /\ UNCHANGED <<mode, after, view, direct, origin, typing, lic, pend, win, pre, mem, plays>> /\ same

PlayEsc ==
    /\ Shown
    /\ CASE svc = "youtube" /\ menu -> menu' = FALSE /\ KeepWindow /\ UNCHANGED <<mem, mode, after>>
         [] win.st = "full" /\ ~(svc = "youtube" /\ menu) -> Toggle /\ UNCHANGED <<menu, mode, after>>
         [] win.st # "full" /\ svc = "netflix" /\ menu -> menu' = FALSE /\ KeepWindow /\ UNCHANGED <<mem, mode, after>>
         [] win.st # "full" /\ ~menu ->
                /\ IF svc = "youtube" /\ mode = "playing" /\ YtEsc = "stay" THEN UNCHANGED <<mode, after>> ELSE Close("back")
                /\ KeepWindow /\ UNCHANGED <<menu, mem>>
    /\ UNCHANGED <<view, direct, origin, typing, lic, pend, plays>> /\ same

PlayQ ==
    /\ Shown
    /\ IF typing THEN UNCHANGED <<mode, after>> ELSE Close("back")
    /\ UNCHANGED <<view, direct, origin, typing, menu, lic, pend, win, pre, mem, plays>> /\ same

PlayBackspace ==        \* typing: deletes a letter. Netflix: no action
    /\ Shown
    /\ IF typing \/ svc # "youtube" THEN UNCHANGED <<mode, after>> ELSE Close("back")
    /\ UNCHANGED <<view, direct, origin, typing, menu, lic, pend, win, pre, mem, plays>> /\ same

BackButton ==
    /\ Shown /\ Close("back")
    /\ UNCHANGED <<view, direct, origin, typing, menu, lic, pend, win, pre, mem, plays>> /\ same

PlayNext ==             \* the next episode, the next video of a playlist, Shift+N, Shift+P
    /\ mode = "playing" /\ plays < MaxPlays
    /\ Close("next")
    /\ UNCHANGED <<view, direct, origin, typing, menu, lic, pend, win, pre, mem, plays>> /\ same

TitleEnd ==             \* the post-play screen, or the last episode closes the player
    /\ mode = "playing"
    /\ \/ mode' = "postplay" /\ UNCHANGED after
       \/ Close("back")
    /\ menu' = FALSE /\ typing' = FALSE
    /\ UNCHANGED <<view, direct, origin, lic, pend, win, pre, mem, plays>> /\ same

PostPlayKey(a) ==       \* Esc, Enter, the button: "back". Q: "quit" (REQ-UX-034)
    /\ mode = "postplay" /\ Close(a)
    /\ UNCHANGED <<view, direct, origin, typing, menu, lic, pend, win, pre, mem, plays>> /\ same

PlayError ==
    /\ mode = "playing"
    /\ mode' = "error" /\ menu' = FALSE /\ typing' = FALSE
    /\ UNCHANGED <<after, view, direct, origin, lic, pend, win, pre, mem, plays>> /\ same

Restart ==              \* E123 retry, or the license expired: the old engine is finished on the thread first
    /\ mode \in {"playing", "error"} /\ plays < MaxPlays /\ svc = "netflix"
    /\ mode' = "starting" /\ plays' = plays + 1
    /\ lic' = FALSE /\ pend' = IF lic THEN "lic" ELSE "none"
    /\ menu' = FALSE /\ typing' = FALSE
    /\ UNCHANGED <<after, view, direct, origin, win, pre, mem>> /\ same

(* The window is closed, Ctrl-C, or lead revokes the lease (SIGINT) *)
CloseWindow ==
    /\ mode \notin {"off", "closing"}
    /\ Close("quit")
    /\ IF mode = "starting" THEN DropStart ELSE UNCHANGED <<lic, pend>>
    /\ UNCHANGED <<view, direct, origin, typing, menu, win, pre, mem, plays>> /\ same

(* end_play: finish_engine releases the license, then the page comes back *)
Release ==
    /\ mode = "closing" /\ lic
    /\ lic' = FALSE
    /\ UNCHANGED <<mode, after, view, direct, origin, typing, menu, pend, win, pre, mem, plays>> /\ same

Closed ==
    /\ mode = "closing" /\ (ReleaseFirst => ~lic)
    /\ CASE after = "back" -> mode' = "browse" /\ BackView /\ ToBrowse /\ UNCHANGED plays
         [] after = "next" -> mode' = "starting" /\ plays' = plays + 1 /\ KeepWindow /\ UNCHANGED <<view, direct>>
         [] after = "quit" -> pend = "none" /\ mode' = "off" /\ KeepWindow /\ UNCHANGED <<view, direct, plays>>
    /\ after' = "back" /\ typing' = FALSE /\ menu' = FALSE
    /\ UNCHANGED <<origin, lic, pend, mem>> /\ same

-----------------------------------------------------------------------------
(* Part "play": the Netflix lease. tools/nflease.py *)

Grant ==
    /\ ~lease /\ mode = "off" /\ runs < MaxRuns
    /\ lease' = TRUE
    /\ UNCHANGED <<mode, after, svc, view, direct, origin, typing, menu, lic, pend, win, pre, mem, runs, plays>>

ReturnLease ==
    /\ lease /\ (ReturnCheck => mode = "off")
    /\ lease' = FALSE
    /\ UNCHANGED <<mode, after, svc, view, direct, origin, typing, menu, lic, pend, win, pre, mem, runs, plays>>

-----------------------------------------------------------------------------
Must == PendStep \/ Release \/ Closed          \* the program does these by itself
User == \/ \E s \in {"netflix", "youtube"} : StartApp(s)
        \/ ChangeWindow \/ ChangeView \/ Focus \/ ToggleBrowse \/ BrowseQ \/ PlayStart
        \/ StartEsc \/ PlayF \/ OpenMenu \/ PlayEsc \/ PlayQ \/ PlayBackspace \/ BackButton
        \/ PlayNext \/ \E a \in {"back", "quit"} : PostPlayKey(a)
        \/ CloseWindow \/ Grant \/ ReturnLease
World == GetLicense \/ StartOk \/ StartFail \/ TitleEnd \/ PlayError \/ Restart

InPlay(A) == part = "play" /\ A /\ UNCHANGED <<part, feed, res>>
PlayPart == InPlay(Must \/ User \/ World)

(* The normal ends. This step changes nothing, so TLC does not call these states a deadlock. *)
Finished ==
    \/ part = "feed" /\ feed.rev = MaxLoads /\ feed.inflight = {} /\ ~feed.failed /\ feed.next = None
    \/ part = "resume" /\ res.opens = MaxOpens /\ ~res.open /\ ~res.playing
    \/ part = "play" /\ mode = "off" /\ runs = MaxRuns /\ ~lease
Done == Finished /\ UNCHANGED vars

Init ==
    /\ part \in {"feed", "resume", "play"}
    /\ feed = NoFeed /\ res = NoPage
    /\ mode = "off" /\ after = "back" /\ svc = "youtube" /\ view = "home" /\ direct = FALSE /\ origin = "home"
    /\ typing = FALSE /\ menu = FALSE /\ lic = FALSE /\ pend = "none"
    /\ win = [st |-> "normal", size |-> 1, rest |-> "normal"] /\ pre = None
    /\ IF part = "play" THEN mem \in [browse : Screens, player : Screens \cup {None}]    \* any settings.json
       ELSE mem = [browse |-> [st |-> "normal", size |-> 1], player |-> None]
    /\ lease = FALSE /\ runs = 0 /\ plays = 0

Next == FeedNext \/ ResumeNext \/ PlayPart \/ Done

Fairness ==
    /\ WF_vars(InPlay(PendStep)) /\ WF_vars(InPlay(Release)) /\ WF_vars(InPlay(Closed))
    /\ WF_vars(InPlay(CloseWindow))       \* who runs the program ends it at some time
    /\ WF_vars(InPlay(ReturnLease))       \* the holder of the lease returns it after that

Spec == Init /\ [][Next]_vars /\ Fairness

-----------------------------------------------------------------------------
(* Properties *)

TypeOK ==
    /\ part \in {"feed", "resume", "play"}
    /\ feed.rev \in 0..MaxLoads /\ feed.load \in {"none", "loading", "ready", "failed"}
    /\ feed.next \in Tokens \cup {None, Chip} /\ feed.empty \in 0..MaxEmpty
    /\ res.pos \in Positions /\ res.start \in Positions /\ res.opens \in 0..MaxOpens
    /\ mode \in {"off", "browse"} \cup Playing /\ after \in {"back", "next", "quit"}
    /\ svc \in {"netflix", "youtube"} /\ view \in {"home", "details", "watch"} /\ origin \in {"home", "details", "watch"}
    /\ direct \in BOOLEAN /\ typing \in BOOLEAN /\ menu \in BOOLEAN /\ lic \in BOOLEAN /\ lease \in BOOLEAN
    /\ pend \in {"none", "run", "lic"} /\ win \in Windows /\ pre \in Windows \cup {None}
    /\ mem \in [browse : Screens, player : Screens \cup {None}]
    /\ runs \in 0..MaxRuns /\ plays \in 0..MaxPlays

(* REQ-FML-040 *)
Requests == {q \in feed.inflight : q.rev = feed.rev}
NoRequestWithoutToken == feed.more => \E q \in Requests : q.tok # None
OneRequest == Cardinality(Requests) <= 1
SentOnce ==
    /\ \A i, j \in 1..Len(feed.answered) : feed.answered[i] = feed.answered[j] => i = j
    /\ \A q \in Requests, i \in 1..Len(feed.answered) : q.tok # feed.answered[i]
CardTokenOnly == feed.next # Chip /\ \A q \in feed.inflight : q.tok # Chip
(* A list that stopped at a repeated token or after MaxEmpty empty pages has no usable token left. *)
EndLine == feed.load = "ready" /\ feed.next = None /\ ~feed.more /\ feed.cards       \* SecState::ended
EndLineWithoutToken == EndLine => feed.real = None \/ feed.stop
(* No page is lost, none is there twice: page 1, then the page of each token, in the order of the tokens. *)
PagesInOrder ==
    /\ Len(feed.added) = Len(feed.given)
    /\ \A i \in 1..Len(feed.added) : feed.added[i] = IF i = 1 THEN None ELSE feed.given[i - 1]

(* REQ-FML-041. A second play of the same watch page goes on where the first one stopped
   (docs/design/Y-UI-WATCH.md). A new page never does. *)
ResumeFromService ==
    res.playing =>
        CASE res.via = "id" -> res.start = 0
          [] res.via = "chapter" -> TRUE
          [] res.via = "page" -> res.start = IF res.stopped = None THEN ResumeStart(res.card) ELSE res.stopped

(* REQ-FML-042 *)
Shows(s) == win'.st = s.st /\ (s.st = "normal" => win'.size = s.size)
YouTubeOpensInWindow ==
    [][ svc = "youtube" /\ mode = "browse" /\ mode' = "starting" =>
            LET p == mem.player
            IN  Shows([st |-> IF p # None /\ p.st = "max" THEN "max" ELSE "normal",
                       size |-> IF p = None THEN mem.browse.size ELSE p.size]) ]_vars
ToggleTwice == [][ pre # None /\ (win.st = "full") # (win'.st = "full") /\ mode' = mode => win' = pre ]_vars
YouTubeKeepsMemory ==
    [][ svc = "youtube" /\ mode \in Playing /\ "full" \in {win.st, win'.st} => mem'.player = mem.player ]_vars
BrowseWindowBack ==
    /\ [][ (mode \in Playing) => mem'.browse = mem.browse ]_vars
    /\ [][ (mode \in Playing) /\ mode' = "browse" => Shows(mem.browse) ]_vars
NextKeepsWindow == [][ mode = "closing" /\ mode' = "starting" => win' = win ]_vars

(* REQ-FML-043 *)
EscYouTube ==
    [][ svc = "youtube" /\ mode = "playing" /\ PlayEsc =>
            /\ mode' = "playing"
            /\ IF menu THEN ~menu' /\ win' = win ELSE win'.st # "full" ]_vars
EscOther ==
    [][ svc = "netflix" /\ mode = "playing" /\ PlayEsc =>
            IF win.st = "full" THEN mode' = "playing" /\ win'.st # "full"
            ELSE IF menu THEN mode' = "playing" /\ ~menu'
            ELSE mode' = "closing" /\ after' = "back" ]_vars
QKey ==
    /\ [][ mode = "playing" /\ PlayQ => IF typing THEN mode' = "playing" ELSE mode' = "closing" /\ after' = "back" ]_vars
    /\ [][ mode = "browse" /\ BrowseQ => IF typing THEN mode' = "browse" ELSE mode' = "closing" /\ after' = "quit" ]_vars
BackspaceKey ==
    [][ mode = "playing" /\ PlayBackspace =>
            IF svc = "youtube" /\ ~typing THEN mode' = "closing" /\ after' = "back" ELSE mode' = "playing" ]_vars
BackToOrigin == [][ (mode \in Playing) /\ mode' = "browse" => view' = origin ]_vars

(* REQ-FML-044 *)
PlayOnlyWithLease == (svc = "netflix" /\ mode # "off") \/ lic \/ pend = "lic" => lease
OneLicense == ~(lic /\ pend # "none")
ReleaseBeforeBack ==
    /\ mode \in {"off", "browse"} => ~lic
    /\ mode = "off" => pend = "none"
LeaseReturned == lease ~> ~lease
PlayCloses == mode = "closing" ~> mode # "closing"
=============================================================================
