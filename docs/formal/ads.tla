-------------------------------- MODULE ads --------------------------------
(* The ads of a YouTube playback (FORMAL-ADS, docs/requirements/formal.md REQ-FML-030..036).
   docs/formal/ads.md lists what is abstracted away and which function each action is.

   1 playback: the player response, the pre-roll ads (each with an engine of its own), then the
   video with its mid-roll breaks. An ad has positions 0..AdLen, the video 0..VideoLen; segment i
   goes from position i to i + 1. A real mid-roll ad stops the play (before Y-ADS-MIDROLL). *)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    None,
    MaxAds,          \* pre-roll ads in a response
    AdLen, VideoLen,
    SkipTimes,       \* skip times that an ad can have; None: it cannot be skipped
    BreakPos,        \* positions of mid-roll breaks, each > 0 and < VideoLen
    Starts,          \* where the video starts (0, or a resume position)
    MaxReloads,      \* RELOAD_PLAYER_RESPONSE answered in 1 playback
    Unlisted,        \* an ad that no list names, before the video. "drop": not played. "play": 1 more ad
    NextChecksError  \* TRUE: no next stage after an ad whose engine has an error

ASSUME /\ Unlisted \in {"drop", "play"} /\ NextChecksError \in BOOLEAN
       /\ BreakPos \subseteq 1..(VideoLen - 1) /\ Starts \subseteq 0..(VideoLen - 1)
       /\ SkipTimes \subseteq (0..AdLen) \cup {None}

VARIABLES
    stage,     \* open | askstart | next | ad | video | error (the message is shown) | over
    ads,       \* the ads in play order: the skip time, and whether a list named the ad
    idx,       \* the ad that plays, or the next one
    phase,     \* AdPlayer: ad | content
    pos,       \* the position of the ad's engine
    got,       \* segments of this ad that arrived
    err,       \* the engine of this ad: none | net | decode
    failed,    \* the watch thread of the ad stage saw the network error
    fatal,     \* State::fatal of the connection: no track gets anything after it
    unl,       \* an ad that no list names: none | due (the service sends it before the video) | sent
    vgot,      \* segments of the video that arrived (also during an ad)
    vnext,     \* the next segment that the video's engine takes
    vpos,      \* the position of the video
    ans,       \* mid-roll breaks: unread | absent | new | asked | playon | stop
    reloads,
    (* what happened, for the properties; the guards read only `pressed` and `started` *)
    watched,   \* how much of each ad played
    pressed,   \* ads where the user pressed the skip button
    asks,      \* asks of ad_break by position; 0 is the break before the video
    broken,    \* an ad failed, or an ad came that the player does not play
    started,   \* the engine got a segment of the video
    late       \* the engine got a segment of the video after `broken`

adVars == <<ads, idx, phase, pos, got, err, failed>>
videoVars == <<vgot, vnext, vpos>>
vars == <<stage, adVars, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, broken, started, late>>

AdIds == 1..(MaxAds + 1)          \* 1 more for the ad that no list names
Ads == [skip : SkipTimes, listed : BOOLEAN]
Lists == UNION {[1..n -> [skip : SkipTimes, listed : {TRUE}]] : n \in 0..MaxAds}
Live == stage \in {"ad", "video"}

-----------------------------------------------------------------------------
(* The start. src/youtube_play.rs prepare *)

Init ==
    /\ stage = "open" /\ ads = <<>> /\ idx = 1 /\ phase = "content" /\ pos = 0 /\ got = 0
    /\ err = "none" /\ failed = FALSE /\ fatal = FALSE
    /\ unl \in {"none", "due"} /\ vgot = 0 /\ vnext = 0 /\ vpos = 0
    /\ ans = [b \in BreakPos |-> "unread"] /\ reloads = 0
    /\ watched = [n \in AdIds |-> 0] /\ pressed = {} /\ asks = [p \in BreakPos \cup {0} |-> 0]
    /\ broken = FALSE /\ started = FALSE /\ late = FALSE

(* The play stops with a message. The ad failed, or it is one that the player does not play. *)
Stop == stage' = "error" /\ broken' = TRUE

TakeAds(l) ==
    /\ ads' = l /\ phase' = IF l = <<>> THEN "content" ELSE "ad"
    /\ stage' = "next"
    /\ UNCHANGED <<idx, pos, got, err, failed, broken>>

(* The player response: only ads that the player can play, or only forecasts (l is empty) *)
OpenAds(l) ==
    /\ stage = "open" /\ TakeAds(l)
    /\ UNCHANGED <<fatal, unl, videoVars, ans, reloads, watched, pressed, asks, started, late>>

(* An unknown renderer, an ad without a stream, a break without its parameters *)
OpenBad ==
    /\ stage = "open" /\ Stop
    /\ UNCHANGED <<adVars, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, started, late>>

(* No pre-roll ad, but a break before the video: ad_break is asked before any SABR request *)
AskStart ==
    /\ stage = "open"
    /\ stage' = "askstart" /\ asks' = [asks EXCEPT ![0] = @ + 1]
    /\ UNCHANGED <<adVars, fatal, unl, videoVars, ans, reloads, watched, pressed, broken, started, late>>

(* l is empty: a forecast only *)
AnswerStart(l) ==
    /\ stage = "askstart" /\ TakeAds(l)
    /\ UNCHANGED <<fatal, unl, videoVars, ans, reloads, watched, pressed, asks, started, late>>

(* An ad that cannot be played, or no answer after the second try *)
AnswerStartBad ==
    /\ stage = "askstart" /\ Stop
    /\ UNCHANGED <<adVars, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, started, late>>

-----------------------------------------------------------------------------
(* The stages. commands/yt_play.rs StageCtx, src/browse.rs next_stage *)

(* `fatal`: the first load of the next engine gives the error. The start position and the mid-roll
   breaks of the responses matter from the video on, so they are picked here (fewer states). *)
NextStage ==
    /\ stage = "next"
    /\ stage' = IF failed \/ fatal \/ (NextChecksError /\ err # "none") THEN "error"
                ELSE IF phase = "ad" THEN "ad" ELSE "video"
    /\ err' = IF stage' = "error" THEN err ELSE "none"
    /\ pos' = 0 /\ got' = 0
    /\ IF stage' = "video" /\ \A b \in BreakPos : ans[b] = "unread"
       THEN /\ vnext' \in Starts /\ vpos' = vnext'
            /\ ans' \in [BreakPos -> {"absent", "new"}]
       ELSE UNCHANGED <<vnext, vpos, ans>>
    /\ UNCHANGED <<ads, idx, phase, failed, fatal, unl, vgot, reloads, watched, pressed, asks, broken, started, late>>

RecvAd ==               \* the next segment of the ad arrives
    /\ stage = "ad" /\ ~fatal /\ err = "none" /\ got < AdLen
    /\ got' = got + 1
    /\ UNCHANGED <<stage, ads, idx, phase, pos, err, failed, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, broken, started, late>>

PlayAd ==
    /\ stage = "ad" /\ err = "none" /\ pos < got
    /\ pos' = pos + 1 /\ watched' = [watched EXCEPT ![idx] = @ + 1]
    /\ UNCHANGED <<stage, ads, idx, phase, got, err, failed, fatal, unl, videoVars, ans, reloads, pressed, asks, broken, started, late>>

(* The engine reached the end. An error of the same pass does not stop this. *)
AdEnd ==
    /\ stage = "ad" /\ pos = AdLen /\ ~failed
    /\ stage' = "next" /\ idx' = idx + 1
    /\ phase' = IF idx + 1 > Len(ads) THEN "content" ELSE "ad"
    /\ UNCHANGED <<ads, pos, got, err, failed, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, broken, started, late>>

CanSkip == phase = "ad" /\ ads[idx].skip # None /\ pos >= ads[idx].skip

(* The button, or Enter. Enter works on the error screen too: ad_skip_pass comes before it. *)
Skip ==
    /\ stage \in {"ad", "error"} /\ idx <= Len(ads) /\ CanSkip
    /\ stage' = "next" /\ phase' = "content" /\ pressed' = pressed \cup {idx}
    /\ idx' = Len(ads) + 1
    /\ UNCHANGED <<ads, pos, got, err, failed, fatal, unl, videoVars, ans, reloads, watched, asks, broken, started, late>>

(* A seek during an ad (drag, arrow keys, digits) is blocked: nothing changes *)
SeekAd ==
    /\ stage = "ad"
    /\ \E p \in 0..AdLen : pos' = pos
    /\ UNCHANGED <<stage, ads, idx, phase, got, err, failed, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, broken, started, late>>

-----------------------------------------------------------------------------
(* Failures of an ad *)

AdMissing ==            \* a segment does not arrive: the engine pauses on a network error
    /\ stage = "ad" /\ err = "none" /\ got < AdLen
    /\ err' = "net" /\ broken' = TRUE
    /\ UNCHANGED <<stage, ads, idx, phase, pos, got, failed, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, started, late>>

AdWatch ==              \* the watch thread: at most 250 ms later
    /\ stage = "ad" /\ err = "net" /\ ~failed
    /\ failed' = TRUE
    /\ UNCHANGED <<stage, ads, idx, phase, pos, got, err, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, broken, started, late>>

AdStopped ==            \* the stopped engine closes the player
    /\ stage = "ad" /\ failed
    /\ stage' = "over"
    /\ UNCHANGED <<adVars, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, broken, started, late>>

AdDecodeFails ==        \* the error screen
    /\ stage = "ad" /\ err = "none" /\ got > 0
    /\ err' = "decode" /\ broken' = TRUE
    /\ stage' \in IF pos = AdLen THEN {"ad", "error"} ELSE {"error"}
    /\ UNCHANGED <<ads, idx, phase, pos, got, failed, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, started, late>>

(* SSAP, a segment that is broken or of a format the player does not decode, a new player
   response that does not fit the stages. In the video stage: SSAP and the response only. *)
FatalStop ==
    /\ Live /\ ~fatal
    /\ fatal' = TRUE /\ Stop
    /\ UNCHANGED <<adVars, unl, videoVars, ans, reloads, watched, pressed, asks, started, late>>

(* A segment of a video that is neither the video nor a listed ad, before the video *)
UnlistedAd ==
    /\ Live /\ ~fatal /\ unl = "due"
    /\ unl' = "sent" /\ ads' = Append(ads, [skip |-> None, listed |-> FALSE])
    /\ CASE stage = "ad" -> fatal' = TRUE /\ Stop /\ UNCHANGED <<idx, phase>>
         [] stage = "video" /\ Unlisted = "play" /\ pressed = {} ->
                stage' = "next" /\ idx' = Len(ads) + 1 /\ phase' = "ad" /\ UNCHANGED <<fatal, broken>>
         [] stage = "video" /\ (Unlisted = "drop" \/ pressed # {}) -> UNCHANGED <<stage, idx, phase, fatal, broken>>
    /\ UNCHANGED <<pos, got, err, failed, videoVars, ans, reloads, watched, pressed, asks, started, late>>

-----------------------------------------------------------------------------
(* RELOAD_PLAYER_RESPONSE. src/youtube_play.rs Reload, src/youtube_media.rs replace_ads *)

ReloadAd(n, s) ==       \* ad n of the new response is another one
    /\ stage = "ad" /\ ~fatal /\ err = "none" /\ reloads < MaxReloads /\ n <= Len(ads)
    /\ reloads' = reloads + 1
    /\ IF n < idx \/ (n = idx /\ got > 0)      \* it played, or it plays: the new one does not fit
       THEN fatal' = TRUE /\ Stop /\ UNCHANGED <<ads, watched>>
       ELSE /\ ads' = [ads EXCEPT ![n].skip = s] /\ watched' = [watched EXCEPT ![n] = 0]
            /\ UNCHANGED <<stage, fatal, broken>>
    /\ UNCHANGED <<idx, phase, pos, got, err, failed, unl, videoVars, ans, pressed, asks, started, late>>

ReloadBreak(b) ==       \* the new response has break b; an answer stays
    /\ stage = "video" /\ ~fatal /\ reloads < MaxReloads
    /\ reloads' = reloads + 1
    /\ ans' = [ans EXCEPT ![b] = IF @ = "absent" THEN "new" ELSE @]
    /\ UNCHANGED <<stage, adVars, fatal, unl, videoVars, watched, pressed, asks, broken, started, late>>

ReloadStart ==          \* the new response has a break before the video: it is not asked for
    /\ stage = "video" /\ ~fatal /\ reloads < MaxReloads
    /\ reloads' = reloads + 1
    /\ UNCHANGED <<stage, adVars, fatal, unl, videoVars, ans, watched, pressed, asks, broken, started, late>>

-----------------------------------------------------------------------------
(* The video. src/youtube_ads.rs MidrollGate, GatedTrack *)

RecvVideo ==            \* during an ad it is kept (`ahead`), not given; 1 segment is enough for that
    /\ Live /\ ~fatal /\ unl # "due" /\ vgot < (IF stage = "ad" THEN 1 ELSE VideoLen)
    /\ vgot' = vgot + 1
    /\ UNCHANGED <<stage, adVars, fatal, unl, vnext, vpos, ans, reloads, watched, pressed, asks, broken, started, late>>

Held == {b \in BreakPos : b <= vnext /\ ans[b] \notin {"absent", "playon"}}
First(s) == CHOOSE b \in s : \A c \in s : b <= c

GiveVideo ==            \* the engine gets segment vnext
    /\ stage = "video" /\ ~fatal /\ vnext < vgot /\ Held = {}
    /\ vnext' = vnext + 1 /\ started' = TRUE /\ late' = (late \/ broken)
    /\ UNCHANGED <<stage, adVars, fatal, unl, vgot, vpos, ans, reloads, watched, pressed, asks, broken>>

Ask ==                  \* the position is near the segment that the break holds
    /\ stage = "video" /\ ~fatal /\ vnext < VideoLen /\ Held # {} /\ vpos + 1 >= vnext
    /\ ans[First(Held)] = "new"
    /\ ans' = [ans EXCEPT ![First(Held)] = "asked"] /\ asks' = [asks EXCEPT ![First(Held)] = @ + 1]
    /\ UNCHANGED <<stage, adVars, fatal, unl, videoVars, reloads, watched, pressed, broken, started, late>>

(* The answer is kept also when a seek ended the wait *)
AnswerForecast(b) ==
    /\ stage = "video" /\ ans[b] = "asked"
    /\ ans' = [ans EXCEPT ![b] = "playon"]
    /\ UNCHANGED <<stage, adVars, fatal, unl, videoVars, reloads, watched, pressed, asks, broken, started, late>>

AnswerStop(b) ==        \* a real or unknown ad, or no answer after the second try
    /\ stage = "video" /\ ans[b] = "asked"
    /\ ans' = [ans EXCEPT ![b] = "stop"] /\ Stop
    /\ UNCHANGED <<adVars, fatal, unl, videoVars, reloads, watched, pressed, asks, started, late>>

PlayVideo ==
    /\ stage = "video" /\ started /\ vpos < vnext
    /\ vpos' = vpos + 1
    /\ UNCHANGED <<stage, adVars, fatal, unl, vgot, vnext, ans, reloads, watched, pressed, asks, broken, started, late>>

SeekVideo(p) ==
    /\ stage = "video" /\ started
    /\ vpos' = p /\ vnext' = p
    /\ UNCHANGED <<stage, adVars, fatal, unl, vgot, ans, reloads, watched, pressed, asks, broken, started, late>>

VideoEnd ==
    /\ stage = "video" /\ vpos = VideoLen
    /\ stage' = "over"
    /\ UNCHANGED <<adVars, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, broken, started, late>>

Leave ==                \* Q, the back button, the window; also from the error screen
    /\ stage # "over"
    /\ stage' = "over"
    /\ UNCHANGED <<adVars, fatal, unl, videoVars, ans, reloads, watched, pressed, asks, broken, started, late>>

-----------------------------------------------------------------------------
Opens == \/ OpenBad \/ AskStart \/ \E l \in Lists : OpenAds(l)
Answers == AnswerStartBad \/ \E l \in Lists : AnswerStart(l)
MidAnswers == \E b \in BreakPos : AnswerForecast(b) \/ AnswerStop(b)

Done == stage = "over" /\ UNCHANGED vars        \* the normal end, not a deadlock

Next ==
    \/ Opens \/ Answers \/ NextStage \/ RecvAd \/ PlayAd \/ AdEnd \/ Skip \/ SeekAd
    \/ AdMissing \/ AdWatch \/ AdStopped \/ AdDecodeFails \/ FatalStop \/ UnlistedAd
    \/ \E n \in AdIds, s \in SkipTimes : ReloadAd(n, s)
    \/ \E b \in BreakPos : ReloadBreak(b)
    \/ ReloadStart
    \/ RecvVideo \/ GiveVideo \/ Ask \/ MidAnswers \/ PlayVideo \/ VideoEnd
    \/ \E p \in 0..(VideoLen - 1) : SeekVideo(p)
    \/ Leave \/ Done

Fairness ==
    /\ WF_vars(Opens) /\ WF_vars(Answers) /\ WF_vars(NextStage)
    /\ WF_vars(RecvAd) /\ WF_vars(UnlistedAd) /\ WF_vars(RecvVideo)     \* the service delivers
    /\ WF_vars(PlayAd) /\ WF_vars(AdEnd) /\ WF_vars(AdWatch) /\ WF_vars(AdStopped)
    /\ WF_vars(GiveVideo) /\ WF_vars(Ask) /\ WF_vars(MidAnswers)

Spec == Init /\ [][Next]_vars /\ Fairness

-----------------------------------------------------------------------------
(* Properties *)

TypeOK ==
    /\ stage \in {"open", "askstart", "next", "ad", "video", "error", "over"}
    /\ Len(ads) <= MaxAds + 1 /\ \A n \in 1..Len(ads) : ads[n] \in Ads
    /\ idx \in 1..(MaxAds + 2) /\ phase \in {"ad", "content"}
    /\ pos \in 0..AdLen /\ got \in 0..AdLen /\ pos <= got
    /\ err \in {"none", "net", "decode"} /\ failed \in BOOLEAN /\ fatal \in BOOLEAN
    /\ unl \in {"none", "due", "sent"}
    /\ vgot \in 0..VideoLen /\ vnext \in 0..VideoLen /\ vpos \in 0..VideoLen
    /\ ans \in [BreakPos -> {"unread", "absent", "new", "asked", "playon", "stop"}] /\ reloads \in 0..MaxReloads
    /\ watched \in [AdIds -> 0..AdLen] /\ pressed \subseteq AdIds
    /\ asks \in [BreakPos \cup {0} -> Nat]
    /\ broken \in BOOLEAN /\ started \in BOOLEAN /\ late \in BOOLEAN

(* Ad n played to its end, or the user skipped it or an earlier one of the break *)
Over(n) == watched[n] = AdLen \/ \E m \in pressed : m <= n

(* REQ-FML-030 *)
VideoAfterAds == started => stage # "ad" /\ phase = "content"
UnlistedIsAnAd == started => \A n \in 1..Len(ads) : ads[n].listed \/ Over(n)

(* REQ-FML-031 *)
NoAdLeftOut == started => \A n \in 1..Len(ads) : ads[n].listed => Over(n)

(* REQ-FML-032 *)
SkipAfterItsTime == \A n \in pressed : ads[n].skip # None /\ watched[n] >= ads[n].skip
NoAdAfterSkip == \A n \in pressed, m \in AdIds : m > n => watched[m] = 0 /\ ~(stage = "ad" /\ idx = m)

(* REQ-FML-033 *)
NoVideoAfterFailure == ~late
FailureStops == broken ~> stage \in {"error", "over"}

(* REQ-FML-034 *)
AskOnce == \A p \in DOMAIN asks : asks[p] <= 1
BreakHolds == [][ stage = "video" /\ GiveVideo => \A b \in BreakPos : b <= vnext => ans[b] \in {"absent", "playon"} ]_vars
ForecastPlaysOn ==
    /\ [][ \A b \in BreakPos : AnswerForecast(b) => stage' = "video" /\ broken' = broken ]_vars
    /\ [][ AnswerStart(<<>>) => stage' = "next" /\ phase' = "content" /\ broken' = broken ]_vars

(* (d): from the video stage on, the break before the video is not asked for *)
NoLateStartAsk == [][ stage = "video" \/ started => asks'[0] = asks[0] ]_vars

(* REQ-FML-035 *)
VideoStarts == <>(started \/ broken \/ stage = "over")

(* REQ-FML-036: only playing moves the position of an ad *)
SeekBlockedInAd == stage = "ad" => pos = watched[idx]
=============================================================================
