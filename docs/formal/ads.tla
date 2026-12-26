-------------------------------- MODULE ads --------------------------------
(* The ads of a YouTube playback (FORMAL-ADS, docs/requirements/formal.md REQ-FML-030..036;
   FORMAL-ADS-MIDROLL).
   docs/formal/ads.md lists what is abstracted away and which function each action is.

   1 playback: the player response, the pre-roll ads (each with an engine of its own), then the
   video with its mid-roll breaks. An ad has positions 0..AdLen, the video 0..VideoLen; segment i
   goes from position i to i + 1. At a mid-roll break with real ads the video stops, the ads play,
   and the video goes on from where it stopped. *)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    None,
    MaxAds,          \* ads before the video in a response, and ads of a mid-roll break
    AdLen, VideoLen,
    SkipTimes,       \* skip times that an ad can have; None: it cannot be skipped
    BreakPos,        \* positions of mid-roll breaks, each > 0 and < VideoLen
    Starts,          \* where the video starts (0, or a resume position)
    MaxReloads,      \* RELOAD_PLAYER_RESPONSE answered in 1 playback
    Unlisted,        \* a segment of a video that no list names, before the video. "stop": the play
                     \* stops. "drop": the segment is dropped
    SkipEndsBreak,   \* TRUE: such a segment is dropped from the skip of an ad on. FALSE: only from the
                     \* start of the video stage on, before that it stops the play
    NextChecksError, \* TRUE: no next stage after an ad whose engine has an error
    StopAtBreak      \* TRUE: a break that stops the play stops it at its position, also when the
                     \* engine has segments after it. FALSE: at the next segment that the engine takes

ASSUME /\ Unlisted \in {"stop", "drop"} /\ SkipEndsBreak \in BOOLEAN
       /\ NextChecksError \in BOOLEAN /\ StopAtBreak \in BOOLEAN
       /\ BreakPos \subseteq 1..(VideoLen - 1) /\ Starts \subseteq 0..(VideoLen - 1)
       /\ SkipTimes \subseteq (0..AdLen) \cup {None}

VARIABLES
    stage,     \* open | askstart | next | ad | video | error (the message is shown) | over
    ads,       \* the ads in play order, each with its skip time
    idx,       \* the ad that plays, or the next one
    phase,     \* AdPlayer: ad | content
    pos,       \* the position of the ad's engine
    got,       \* segments of this ad that arrived
    err,       \* the engine of this ad: none | net | decode
    failed,    \* the watch thread of the ad stage saw the network error
    fatal,     \* State::fatal of the connection: no track gets anything after it
    unl,       \* a segment of a video that no list names stops the play: before | over (the video
               \* has started). seen: one came in "before"
    skipped,   \* State::skipped: the user skipped the break that plays or played last. FALSE again
               \* once the video plays: `unl` is "over" then
    vgot,      \* segments of the video that arrived (also during an ad)
    vnext,     \* the next segment that the video's engine takes
    vpos,      \* the position of the video
    ans,       \* mid-roll breaks: unread | absent | new | asked | playon | ads | stop
    brk,       \* the mid-roll break whose ads are in `ads`, until the video goes on; or None
    reloads,
    (* what happened, for the properties; the guards read only `started` *)
    watched,   \* how much of each ad of `ads` played
    pressed,   \* ads of `ads` where the user pressed the skip button
    asks,      \* asks of ad_break by position; 0 is the break before the video
    broken,    \* an ad failed, or an ad came that the player does not play
    started,   \* the engine got a segment of the video (after a mid-roll break: a new engine)
    late,      \* the engine got a segment of the video after `broken`
    bad        \* mid-roll breaks with an answer that the player cannot play, or without an answer

adVars == <<ads, idx, phase, pos, got, err, failed>>
videoVars == <<vgot, vnext, vpos>>
midVars == <<brk, bad>>
vars == <<stage, adVars, fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, broken, started, late, midVars>>

AdIds == 1..MaxAds
Ads == [skip : SkipTimes]
Lists == UNION {[1..n -> Ads] : n \in 0..MaxAds}
Live == stage \in {"ad", "video"}

-----------------------------------------------------------------------------
(* The start. src/youtube_play.rs prepare *)

Init ==
    /\ stage = "open" /\ ads = <<>> /\ idx = 1 /\ phase = "content" /\ pos = 0 /\ got = 0
    /\ err = "none" /\ failed = FALSE /\ fatal = FALSE
    /\ unl = "before" /\ skipped = FALSE /\ vgot = 0 /\ vnext = 0 /\ vpos = 0
    /\ ans = [b \in BreakPos |-> "unread"] /\ reloads = 0
    /\ watched = [n \in AdIds |-> 0] /\ pressed = {} /\ asks = [p \in BreakPos \cup {0} |-> 0]
    /\ broken = FALSE /\ started = FALSE /\ late = FALSE
    /\ brk = None /\ bad = {}

(* The play is over. The rest goes back to its start value: 1 end state, not 1 for each way there. *)
End ==
    /\ stage' = "over"
    /\ ads' = <<>> /\ idx' = 1 /\ phase' = "content" /\ pos' = 0 /\ got' = 0
    /\ err' = "none" /\ failed' = FALSE /\ fatal' = FALSE
    /\ unl' = "before" /\ skipped' = FALSE /\ vgot' = 0 /\ vnext' = 0 /\ vpos' = 0
    /\ ans' = [b \in BreakPos |-> "unread"] /\ reloads' = 0
    /\ watched' = [n \in AdIds |-> 0] /\ pressed' = {} /\ asks' = [p \in BreakPos \cup {0} |-> 0]
    /\ broken' = FALSE /\ started' = FALSE /\ late' = FALSE
    /\ brk' = None /\ bad' = {}

(* The play stops with a message. The ad failed, or it is one that the player does not play. *)
Stop == stage' = "error" /\ broken' = TRUE

TakeAds(l) ==
    /\ ads' = l /\ phase' = IF l = <<>> THEN "content" ELSE "ad"
    /\ stage' = "next"
    /\ UNCHANGED <<idx, pos, got, err, failed, broken>>

(* The player response: only ads that the player can play, or only forecasts (l is empty) *)
OpenAds(l) ==
    /\ stage = "open" /\ TakeAds(l)
    /\ UNCHANGED <<fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, started, late, midVars>>

(* An unknown renderer, an ad without a stream, a break without its parameters *)
OpenBad ==
    /\ stage = "open" /\ Stop
    /\ UNCHANGED <<adVars, fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, started, late, midVars>>

(* No pre-roll ad, but a break before the video: ad_break is asked before any SABR request *)
AskStart ==
    /\ stage = "open"
    /\ stage' = "askstart" /\ asks' = [asks EXCEPT ![0] = @ + 1]
    /\ UNCHANGED <<adVars, fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, broken, started, late, midVars>>

(* l is empty: a forecast only *)
AnswerStart(l) ==
    /\ stage = "askstart" /\ TakeAds(l)
    /\ UNCHANGED <<fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, started, late, midVars>>

(* An ad that cannot be played, or no answer after the second try *)
AnswerStartBad ==
    /\ stage = "askstart" /\ Stop
    /\ UNCHANGED <<adVars, fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, started, late, midVars>>

-----------------------------------------------------------------------------
(* The stages. commands/yt_play.rs StageCtx, src/browse.rs next_stage *)

(* `fatal`: the first load of the next engine gives the error. The start position and the mid-roll
   breaks of the responses matter from the video on, so they are picked here (fewer states).
   After the ads of a break the video goes on where it stopped: at the break, or where a seek past
   the break went. From now on the segments pass the break. *)
NextStage ==
    /\ stage = "next"
    /\ stage' = IF failed \/ fatal \/ (NextChecksError /\ err # "none") THEN "error"
                ELSE IF phase = "ad" THEN "ad" ELSE "video"
    /\ err' = IF stage' = "error" THEN err ELSE "none"
    /\ pos' = 0 /\ got' = 0
    /\ CASE stage' = "video" /\ brk # None ->
                vnext' = vpos /\ ans' = [ans EXCEPT ![brk] = "playon"] /\ brk' = None /\ UNCHANGED vpos
         [] stage' = "video" /\ \A b \in BreakPos : ans[b] = "unread" ->
                /\ vnext' \in Starts /\ vpos' = vnext'
                /\ ans' \in [BreakPos -> {"absent", "new"}] /\ UNCHANGED brk
         [] OTHER -> UNCHANGED <<vnext, vpos, ans, brk>>
    /\ UNCHANGED <<ads, idx, phase, failed, fatal, unl, skipped, vgot, reloads, watched, pressed, asks, broken, started, late, bad>>

RecvAd ==               \* the next segment of the ad arrives
    /\ stage = "ad" /\ ~fatal /\ err = "none" /\ got < AdLen
    /\ got' = got + 1
    /\ UNCHANGED <<stage, ads, idx, phase, pos, err, failed, fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, broken, started, late, midVars>>

PlayAd ==
    /\ stage = "ad" /\ err = "none" /\ pos < got
    /\ pos' = pos + 1 /\ watched' = [watched EXCEPT ![idx] = @ + 1]
    /\ UNCHANGED <<stage, ads, idx, phase, got, err, failed, fatal, unl, skipped, videoVars, ans, reloads, pressed, asks, broken, started, late, midVars>>

(* The engine reached the end. An error of the same pass does not stop this. *)
AdEnd ==
    /\ stage = "ad" /\ pos = AdLen /\ ~failed
    /\ stage' = "next" /\ idx' = idx + 1
    /\ phase' = IF idx + 1 > Len(ads) THEN "content" ELSE "ad"
    /\ UNCHANGED <<ads, pos, got, err, failed, fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, broken, started, late, midVars>>

CanSkip == phase = "ad" /\ ads[idx].skip # None /\ pos >= ads[idx].skip

(* The button, or Enter. Main does not take a skip once the engine has an error (Player::ad_error).
   The model does: it stands for a skip just before the error, which is seen when the engine is
   finished. NextStage stops both. After a skip the video is next: the break is over (`skipped`). *)
Skip ==
    /\ stage \in {"ad", "error"} /\ idx <= Len(ads) /\ CanSkip
    /\ stage' = "next" /\ phase' = "content" /\ pressed' = pressed \cup {idx}
    /\ idx' = Len(ads) + 1
    /\ skipped' = TRUE
    /\ UNCHANGED <<ads, pos, got, err, failed, fatal, unl, videoVars, ans, reloads, watched, asks, broken, started, late, midVars>>

(* A seek during an ad (drag, arrow keys, digits) is blocked: nothing changes *)
SeekAd ==
    /\ stage = "ad"
    /\ \E p \in 0..AdLen : pos' = pos
    /\ UNCHANGED <<stage, ads, idx, phase, got, err, failed, fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, broken, started, late, midVars>>

-----------------------------------------------------------------------------
(* Failures of an ad *)

AdMissing ==            \* a segment does not arrive: the engine pauses on a network error
    /\ stage = "ad" /\ err = "none" /\ got < AdLen
    /\ err' = "net" /\ broken' = TRUE
    /\ UNCHANGED <<stage, ads, idx, phase, pos, got, failed, fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, started, late, midVars>>

AdWatch ==              \* the watch thread: at most 250 ms later
    /\ stage = "ad" /\ err = "net" /\ ~failed
    /\ failed' = TRUE
    /\ UNCHANGED <<stage, ads, idx, phase, pos, got, err, fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, broken, started, late, midVars>>

AdStopped ==            \* the stopped engine closes the player
    /\ stage = "ad" /\ failed
    /\ End

AdDecodeFails ==        \* the error screen
    /\ stage = "ad" /\ err = "none" /\ got > 0
    /\ err' = "decode" /\ broken' = TRUE
    /\ stage' \in IF pos = AdLen THEN {"ad", "error"} ELSE {"error"}
    /\ UNCHANGED <<ads, idx, phase, pos, got, failed, fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, started, late, midVars>>

(* SSAP, a segment that is broken or of a format the player does not decode, a new player
   response that does not fit the stages. In the video stage: SSAP and the response only. *)
FatalStop ==
    /\ Live /\ ~fatal
    /\ fatal' = TRUE /\ Stop
    /\ UNCHANGED <<adVars, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, started, late, midVars>>

(* A segment of a video that is neither the video nor a listed ad (decision 245). It stops the play
   before the video starts, and in each ad stage. After the user skipped this break, or in the video
   stage once the video has started, it is dropped. It also comes in "next", between 2 stages:
   State::active is still the ad before (idx > 1). A stop there shows when the next engine loads
   (NextStage). *)
UnlistedDropped ==
    \/ skipped /\ (SkipEndsBreak \/ stage = "video")
    \/ unl = "over" /\ brk = None
UnlistedAd ==
    /\ Live \/ (stage = "next" /\ idx > 1)
    /\ ~fatal
    /\ IF UnlistedDropped THEN UNCHANGED vars
       ELSE /\ unl' = IF unl = "before" THEN "seen" ELSE unl
            /\ IF Unlisted = "drop" THEN UNCHANGED <<stage, fatal, broken>>
               ELSE /\ fatal' = TRUE /\ broken' = TRUE
                    /\ stage' = IF stage = "next" THEN "next" ELSE "error"
            /\ UNCHANGED <<adVars, skipped, videoVars, ans, reloads, watched, pressed, asks, started, late, midVars>>

-----------------------------------------------------------------------------
(* RELOAD_PLAYER_RESPONSE. src/youtube_play.rs Reload, src/youtube_media.rs replace_ads *)

ReloadAd(n, s) ==       \* ad n before the video is another one in the new response
    /\ stage = "ad" /\ brk = None /\ ~fatal /\ err = "none" /\ reloads < MaxReloads /\ n <= Len(ads)
    /\ reloads' = reloads + 1
    /\ IF n < idx \/ (n = idx /\ got > 0)      \* it played, or it plays: the new one does not fit
       THEN fatal' = TRUE /\ Stop /\ UNCHANGED <<ads, watched>>
       ELSE /\ ads' = [ads EXCEPT ![n].skip = s] /\ watched' = [watched EXCEPT ![n] = 0]
            /\ UNCHANGED <<stage, fatal, broken, midVars>>
    /\ UNCHANGED <<idx, phase, pos, got, err, failed, unl, skipped, videoVars, ans, pressed, asks, started, late, midVars>>

(* During the video, or the ads of a mid-roll break: these ads stay as they are *)
InVideo == stage = "video" \/ (stage = "ad" /\ brk # None)

ReloadBreak(b) ==       \* the new response has break b; an answer stays
    /\ InVideo /\ ~fatal /\ reloads < MaxReloads
    /\ reloads' = reloads + 1
    /\ ans' = [ans EXCEPT ![b] = IF @ = "absent" THEN "new" ELSE @]
    /\ UNCHANGED <<stage, adVars, fatal, unl, skipped, videoVars, watched, pressed, asks, broken, started, late, midVars>>

ReloadStart ==          \* the new response has a break before the video: it is not asked for
    /\ InVideo /\ ~fatal /\ reloads < MaxReloads
    /\ reloads' = reloads + 1
    /\ UNCHANGED <<stage, adVars, fatal, unl, skipped, videoVars, ans, watched, pressed, asks, broken, started, late, midVars>>

-----------------------------------------------------------------------------
(* The video. src/youtube_ads.rs MidrollGate, GatedTrack *)

RecvVideo ==            \* during an ad it is kept (`ahead`), not given; 1 segment is enough for that
    /\ Live /\ ~fatal /\ vgot < (IF stage = "ad" THEN 1 ELSE VideoLen)
    /\ vgot' = vgot + 1
    /\ UNCHANGED <<stage, adVars, fatal, unl, skipped, vnext, vpos, ans, reloads, watched, pressed, asks, broken, started, late, midVars>>

Held == {b \in BreakPos : b <= vnext /\ ans[b] \notin {"absent", "playon"}}
First(s) == CHOOSE b \in s : \A c \in s : b <= c

GiveVideo ==            \* the engine gets segment vnext. With the first one the ads before it are done
    /\ stage = "video" /\ ~fatal /\ vnext < vgot /\ Held = {}
    /\ vnext' = vnext + 1 /\ started' = TRUE /\ late' = (late \/ broken)
    /\ unl' = (IF unl = "before" THEN "over" ELSE unl) /\ skipped' = FALSE
    /\ IF started THEN UNCHANGED <<ads, idx, watched, pressed>>
       ELSE ads' = <<>> /\ idx' = 1 /\ watched' = [n \in AdIds |-> 0] /\ pressed' = {}
    /\ UNCHANGED <<stage, phase, pos, got, err, failed, fatal, vgot, vpos, ans, reloads, asks, broken, midVars>>

SendAsk(b) ==
    /\ ans[b] = "new"
    /\ ans' = [ans EXCEPT ![b] = "asked"] /\ asks' = [asks EXCEPT ![b] = @ + 1]
    /\ UNCHANGED <<stage, adVars, fatal, unl, skipped, videoVars, reloads, watched, pressed, broken, started, late, midVars>>

(* The position is near the segment that the break holds *)
AtHeld == stage = "video" /\ ~fatal /\ vnext < VideoLen /\ Held # {} /\ vpos + 1 >= vnext

Ask == AtHeld /\ SendAsk(First(Held))

AskAhead(b) ==          \* the position is near the break or past it; not while another break is not over
    /\ stage = "video" /\ ~fatal /\ vpos + 1 >= b
    /\ \A c \in BreakPos : ans[c] \notin {"asked", "ads"}
    /\ SendAsk(b)

(* An answer: does it have real ads, is there one that cannot be played, an item that is not known.
   None: no answer after the second try. Who has no receiver (the browse window) gives "stop" for
   real ads too: `receiver` is FALSE. *)
Responses == [real : BOOLEAN, unplayable : BOOLEAN, unknown : BOOLEAN] \cup {None}
IsBad(r) == r = None \/ r.unplayable \/ r.unknown
Verdict(r, receiver) ==
    IF IsBad(r) THEN "stop" ELSE IF ~r.real THEN "playon" ELSE IF receiver THEN "ads" ELSE "stop"

(* The answer is kept also when a seek ended the wait, or when the ads of another break play *)
Answer(b, r, receiver) ==
    /\ stage \in {"video", "next", "ad"} /\ ans[b] = "asked"
    /\ ans' = [ans EXCEPT ![b] = Verdict(r, receiver)]
    /\ bad' = IF IsBad(r) THEN bad \cup {b} ELSE bad
    /\ UNCHANGED <<stage, adVars, fatal, unl, skipped, videoVars, reloads, watched, pressed, asks, broken, started, late, brk>>

(* The breaks with verdict v that the position reached *)
Reached(v) == {b \in BreakPos : b <= vpos /\ ans[b] = v}

(* The message: a segment is needed that a break with "stop" holds *)
BreakStops ==
    /\ \/ AtHeld /\ ans[First(Held)] = "stop"
       \/ StopAtBreak /\ stage = "video" /\ ~fatal /\ Reached("stop") # {}
    /\ Stop
    /\ UNCHANGED <<adVars, fatal, unl, skipped, videoVars, ans, reloads, watched, pressed, asks, started, late, midVars>>

(* The video is at a break with ads, or a seek went past it: its engine ends, the ads l are next *)
BreakAds(l) ==
    /\ stage = "video" /\ ~fatal /\ Reached("ads") # {} /\ l # <<>>
    /\ brk' = First(Reached("ads"))
    /\ stage' = "next" /\ ads' = l /\ idx' = 1 /\ phase' = "ad"
    /\ watched' = [n \in AdIds |-> 0] /\ pressed' = {} /\ skipped' = FALSE /\ started' = FALSE
    /\ UNCHANGED <<pos, got, err, failed, fatal, unl, videoVars, ans, reloads, asks, broken, late, bad>>

PlayVideo ==            \* the pass that finds a break with ads shows no more of the video
    /\ stage = "video" /\ started /\ vpos < vnext
    /\ Reached("ads") = {} /\ (StopAtBreak => Reached("stop") = {})
    /\ vpos' = vpos + 1
    /\ UNCHANGED <<stage, adVars, fatal, unl, skipped, vgot, vnext, ans, reloads, watched, pressed, asks, broken, started, late, midVars>>

SeekVideo(p) ==
    /\ stage = "video" /\ started
    /\ vpos' = p /\ vnext' = p
    /\ UNCHANGED <<stage, adVars, fatal, unl, skipped, vgot, ans, reloads, watched, pressed, asks, broken, started, late, midVars>>

VideoEnd ==
    /\ stage = "video" /\ vpos = VideoLen
    /\ End

Leave ==                \* Q, the back button, the window; also from the error screen
    /\ stage # "over"
    /\ End

-----------------------------------------------------------------------------
Opens == \/ OpenBad \/ AskStart \/ \E l \in Lists : OpenAds(l)
Answers == AnswerStartBad \/ \E l \in Lists : AnswerStart(l)
Asks == Ask \/ \E b \in BreakPos : AskAhead(b)
MidAnswers == \E b \in BreakPos, r \in Responses, v \in BOOLEAN : Answer(b, r, v)
MidAds == \E l \in Lists : BreakAds(l)

Done == stage = "over" /\ UNCHANGED vars        \* the normal end, not a deadlock

Next ==
    \/ Opens \/ Answers \/ NextStage \/ RecvAd \/ PlayAd \/ AdEnd \/ Skip \/ SeekAd
    \/ AdMissing \/ AdWatch \/ AdStopped \/ AdDecodeFails \/ FatalStop \/ UnlistedAd
    \/ \E n \in AdIds, s \in SkipTimes : ReloadAd(n, s)
    \/ \E b \in BreakPos : ReloadBreak(b)
    \/ ReloadStart
    \/ RecvVideo \/ GiveVideo \/ Asks \/ MidAnswers \/ BreakStops \/ MidAds \/ PlayVideo \/ VideoEnd
    \/ \E p \in 0..(VideoLen - 1) : SeekVideo(p)
    \/ Leave \/ Done

Fairness ==
    /\ WF_vars(Opens) /\ WF_vars(Answers) /\ WF_vars(NextStage)
    /\ WF_vars(RecvAd) /\ WF_vars(RecvVideo)     \* the service delivers
    /\ WF_vars(PlayAd) /\ WF_vars(AdEnd) /\ WF_vars(AdWatch) /\ WF_vars(AdStopped)
    /\ WF_vars(GiveVideo) /\ WF_vars(Asks) /\ WF_vars(MidAnswers)
    /\ WF_vars(BreakStops) /\ WF_vars(MidAds) /\ WF_vars(PlayVideo) /\ WF_vars(VideoEnd)

Spec == Init /\ [][Next]_vars /\ Fairness

-----------------------------------------------------------------------------
(* Properties *)

TypeOK ==
    /\ stage \in {"open", "askstart", "next", "ad", "video", "error", "over"}
    /\ Len(ads) <= MaxAds /\ \A n \in 1..Len(ads) : ads[n] \in Ads
    /\ idx \in 1..(MaxAds + 1) /\ phase \in {"ad", "content"}
    /\ pos \in 0..AdLen /\ got \in 0..AdLen /\ pos <= got
    /\ err \in {"none", "net", "decode"} /\ failed \in BOOLEAN /\ fatal \in BOOLEAN
    /\ unl \in {"before", "seen", "over"} /\ skipped \in BOOLEAN
    /\ vgot \in 0..VideoLen /\ vnext \in 0..VideoLen /\ vpos \in 0..VideoLen
    /\ ans \in [BreakPos -> {"unread", "absent", "new", "asked", "playon", "ads", "stop"}]
    /\ brk \in BreakPos \cup {None} /\ bad \subseteq BreakPos /\ reloads \in 0..MaxReloads
    /\ watched \in [AdIds -> 0..AdLen] /\ pressed \subseteq AdIds
    /\ asks \in [BreakPos \cup {0} -> Nat]
    /\ broken \in BOOLEAN /\ started \in BOOLEAN /\ late \in BOOLEAN

(* Ad n played to its end, or the user skipped it or an earlier one of the break *)
Over(n) == watched[n] = AdLen \/ \E m \in pressed : m <= n

SeekStep == \E p \in 0..(VideoLen - 1) : SeekVideo(p)

(* REQ-FML-030 *)
VideoAfterAds == started => stage # "ad" /\ phase = "content"
(* With NoVideoAfterFailure: no segment of the video is given after it *)
UnlistedStops == unl = "seen" => broken
(* The exception, for the pre-roll ads and for each mid-roll break: after a skip of this break the
   segment changes nothing, so the video starts or goes on (VideoStarts). `pressed` has the skips of
   this break only, until the video plays. The 2 properties do not use `skipped`: they check it. *)
UnlistedAfterSkip == [][ pressed # {} /\ UnlistedAd => UNCHANGED <<stage, fatal, broken>> ]_vars
(* Without a skip of this break it is dropped only in the video stage, once the video has started *)
DropsOnlyAfterSkip == UnlistedDropped => pressed # {} \/ (unl = "over" /\ brk = None)

(* REQ-FML-031 *)
FirstSegment == ~started /\ started'
NoAdLeftOut == [][ FirstSegment => \A n \in 1..Len(ads) : Over(n) ]_vars

(* REQ-FML-032 *)
SkipAfterItsTime == \A n \in pressed : ads[n].skip # None /\ watched[n] >= ads[n].skip
NoAdAfterSkip == \A n \in pressed, m \in AdIds : m > n => watched[m] = 0 /\ ~(stage = "ad" /\ idx = m)

(* REQ-FML-033 *)
NoVideoAfterFailure == ~late
FailureStops == broken ~> stage \in {"error", "over"}

(* REQ-FML-033 (b): the video stands still during the ads of a break, and goes on where it stopped *)
VideoWaits == [][ brk # None /\ stage' # "over" => vpos' = vpos /\ (stage' = "video" => vnext' = vpos /\ brk <= vpos) ]_vars
(* A break with ads is over only when its ads are: they were the stages before the video *)
BreakAdsPlay == [][ \A b \in BreakPos : ans[b] = "ads" /\ ans'[b] # "ads" /\ stage' # "over" =>
                        ans'[b] = "playon" /\ brk = b /\ \A n \in 1..Len(ads) : Over(n) ]_vars
(* The video does not play past a break with ads that it reached *)
StopsForAds == [][ stage = "video" /\ stage' = "video" /\ Reached("ads") # {} => vpos' <= vpos \/ SeekStep ]_vars

(* REQ-FML-033 (c) *)
BadBreakHasNoAds == \A b \in bad : ans[b] = "stop" /\ brk # b
NoPlayPastBadBreak == [][ stage = "video" /\ PlayVideo => \A b \in bad : b > vpos ]_vars
BadBreakStops ==        \* at a bad break the stop is the next thing, when no earlier break is open
    stage = "video" /\ ~fatal
    /\ (\E b \in bad : b <= vpos /\ \A c \in BreakPos : c < b => ans[c] \in {"absent", "playon"})
        => ENABLED BreakStops

(* REQ-FML-034 *)
AskOnce == \A p \in DOMAIN asks : asks[p] <= 1
BreakHolds == [][ stage = "video" /\ GiveVideo => \A b \in BreakPos : b <= vnext => ans[b] \in {"absent", "playon"} ]_vars
ForecastPlaysOn ==
    /\ [][ \A b \in BreakPos, v \in BOOLEAN :
             Answer(b, [real |-> FALSE, unplayable |-> FALSE, unknown |-> FALSE], v)
                 => ans'[b] = "playon" /\ stage' = stage /\ broken' = broken ]_vars
    /\ [][ AnswerStart(<<>>) => stage' = "next" /\ phase' = "content" /\ broken' = broken ]_vars

(* (d): from the video stage on, the break before the video is not asked for *)
NoLateStartAsk == [][ stage = "video" \/ started => asks'[0] <= asks[0] ]_vars

(* REQ-FML-035; `started` is FALSE again at a mid-roll break: the video goes on after its ads *)
VideoStarts == []<>(started \/ broken \/ stage = "over")

(* REQ-FML-036: only playing moves the position of an ad *)
SeekBlockedInAd == stage = "ad" => pos = watched[idx]
=============================================================================
