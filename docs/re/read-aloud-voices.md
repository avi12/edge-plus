# Google's, Claude's and ChatGPT's voices in Read Aloud (Edge 159.0.4402.78)

How Edge's Read Aloud finds, lists and speaks with its voices, and how Edge+ puts
Google's, Claude's and ChatGPT's among them. The code is `app/dll/src/voices/edge/`, and the speaker it hands
the texts to is Rust, `app/dll/crates/`.

Evidence: **[static]** from the public PDB, `msedge.dll`, `learning_tools.dll` and
`resources.pak`; **[run]** in a throwaway Edge (own `--user-data-dir` marker, its
own hidden desktop), muted.

**Short answer.** Read Aloud is a script Edge puts into the page. Ours goes in
front of it, adds the voices to the list that script sees, and marks each text
for one of them. Edge's speech controller gets the marked text, and there the DLL
takes it. A site sees neither the voices nor the mark.

The box those voices are picked in has two lists that need none of them, each with a
switch of its own: Microsoft's voices by language, and the device all voices are heard
from ("The voice box and its lists").

## Why the script and not the voice list

A page has one voice list, whoever asks for it. On a web page Edge's script runs in
the page's own frame, in isolated world 4, so a voice added in the browser process
would be in the site's `speechSynthesis.getVoices()` too, and the browser can't
tell the two apart: both ask with an empty URL. [static, run]

But each world has its own `SpeechSynthesis.prototype`. What our script changes
there exists for Edge's script only: with 13 more voices in the reader's world, the
page still counted 324 and its functions were still `[native code]`. [run]

## From script to sound

| step | where | what happens |
|---|---|---|
| list | `GetReadAloudWebScript` `0xf37746a`, `GetReadAloudPdfScript` `0xf377494`, `GetLearningToolsReadingViewScript` `0xf377563` | Edge asks `learning_tools.dll` for the script each time it injects it; the detour puts ours in front |
| mark | in the page | `speak` and `preload` hand the browser a copy of the utterance, whose `lang` is `<token>-<server id>`; it has no `voice`, since Blink takes only real ones |
| speak | `TtsControllerImpl::SpeakNow` `0xf1c9628` | a marked utterance becomes the current one, with our engine id in it, and goes to the speaker |
| fetch early | `TtsControllerImpl::Preload` `0xf1c9690` | Edge's own addition: the next block, to be fetched and not spoken; the same text comes again |
| stop, pause, resume | `TtsExtensionEngine::Stop` `0x1012e8b0`, `Pause` `0x1012e960`, `Resume` `0x1012ea80` | ours when the engine id is ours; the controller calls these directly, past the engine's vtable |
| answer | `TtsControllerImpl::OnTtsEvent` `0xf1c99f0` | start, words and end; Edge moves the highlight |

- The token is random and new for each process. A site can set any `lang` but
  never sees this one.
- `SpeakNow` is taken rather than the engine below it: it first looks the voice
  up, and where it finds none Windows' own voice reads the text. [static]
- `OnTtsEvent` belongs to the UI thread, so the speaker's thread hands its reports
  over through an own message-only window. A browser window would do until it
  closes: what is still posted then is lost, and a reader that misses an end waits
  for ever.
- One utterance is one block of the page, up to 1000 characters. Places in it
  count UTF-16 units. [static, run]
- Closing the tab, leaving the page or losing the profile all end in `Stop`, the
  last one with a null `BrowserContext`. [static, run]

## Where a word is said

Google doesn't time its words by the sound: it spreads a sentence's words evenly over
it and the pause before it, up to 0.9 s off, and leaves out about one in twenty. So
the speaker looks for the words in the sound itself, which it decodes as it arrives,
long before it is heard (`crates/split-core/src/speech/timing/`): the lengths of the
letters' sounds, vowel against consonant, and the pauses, laid over the sound. On 14
recordings in 7 languages the wrong word was lit 8% of the time, against 59% with
Google's own times. [measured outside Edge] A word that is due before enough has
arrived is told at the best guess, and never again. Without an MP3 decoder Google's
times stand.

## Who gets the text

Google, only after a pick. When Google can't read, Microsoft: the nearest of its
voices reads on. When Microsoft fails, nobody: Google is never a stand-in. A sound
device that can't play is nobody's failure: the reader pauses, and no text goes to
another company. [run]

- **The copy is what makes that possible** (`reader_speech.h`). Its events are told
  on to Edge's utterance, so a second copy can read the rest with another voice and
  Edge's script sees one `start`, words that move forward and one `end`. [run] A
  failure is told as `error` (7) to our copy, never to Edge's utterance: Edge's
  script would go on with the next block, and so send the whole page. [static]
- **The second voice begins after the last word told.** The words of a sentence can
  come after seconds of its sound, so when an answer breaks off in the middle of a
  long one, that sentence is read again from its start. [run] A guess at the place
  from the seconds heard could skip text, so there is none.
- **Silence ends after 5 seconds**: for the first answer, a look for a new key
  included, and for each reply after it. Google's replies came at most 0.3 s apart in
  12 texts of 4 languages. [run] A key that Google turns down is met with silence
  too, so the next text reads the key from Gemini's page first.
- **Nearest** is the same `lang` and gender, then the same gender in another region,
  then the same `lang`; an online voice before one of Windows'. A page is not told
  a voice's gender, so the first name decides: `voice_names.g.h`, made by
  `tools/Export-VoiceNames.ps1`. A name that isn't in it matches no gender.
- **Who failed rests for five minutes**, so that the next blocks don't wait:
  Google's voice, then all of Microsoft's online ones, then Windows'. When nobody
  is left the reader pauses, and Play tries them all again.
- Going offline changes no page's list, so `navigator.onLine` decides whether an
  online voice is worth asking. Edge itself would let Windows' default voice read
  for one that is gone. [static]
- **A block over 1000 characters is several utterances, spoken at once.** Blink
  starts the next one as soon as one has failed, so ours wait in a line of the
  script's own. [static, run] Edge preloads the block after it but never the rest of
  this one, so our script does: the parts follow each other within 0.1 s. [run]
- **A marked text is never passed on**: with the switch off, or the DLL leaving, it
  ends as `interrupted` (5), and Edge's script pauses. The hooks stay on with the
  switch off for this. [run]
- **Every hook or none**: when one can't be placed the feature stands down, and no
  voice is listed.

## Claude's voices

They are listed, marked, spoken and replaced on failure the way Google's are; one
speaker reads with both, and a voice's type says whose it is, so a text can't reach
the other service. Each service has its own switch and its own feature bit. The hooks
are the same ones, and Claude's need everything Google's do.

- **Who asks:** Edge's own network code, for the reader's profile ("Asking a service with
  the user's sign-in" below). What is asked and what the answer means is Rust's
  (`crates/split-core/src/claude/`).
- **Voices:** Claude's apps learn them from `GET
  /edge-api/bootstrap/<organization>/app_start?statsig_hashing_algorithm=djb2&growthbook_format=sdk&include_system_prompts=false`,
  in the setting `mobile_deedee_config` of its `org_growthbook.features`, which are named by the
  djb2 hash of their name (`3144359428`). A setting's value is the `force` of its first rule
  that has one, else its `defaultValue`. `speech_input.supported_languages[]` has a `code`, a
  `display_name` and `voices[]` of `id`, `display_name`, `preview_url` and, for some, `gender`
  (`female`, `male`). No accent and no other words. [static, claude.ai's own code
  19.28495.1.0] On 2026-12-29 it named the five English voices (`buttery`, `airy`, `mellow`,
  `glassy`, `rounded`) and 105 for 53 others, a woman's and a man's for each but Arabic, Hebrew's
  `he-a` and `he-b` among them; every voice had a gender. [run] So a page lists the voices of all of
  them, its own language's first, for the box's "Language" field (below), and no voice stands in
  Edge+'s code. The answer tells of the account too, so only the voices are taken from it, and
  its bytes are wiped.
- **A pick stands for the one most like it** where a service has other voices for the page's
  language: of the same gender, else its first (`voicePicked` in `reader_prelude.h`). A voice of
  another language that was picked on purpose stays for pages in the language it was picked on
  (`pageLanguage` in the kept pick).
- **Of a language with voices for several countries** (`fr` and `fr-CA`, `es` and `es-419`,
  `pt` and `pt-PT`, `de` and `de-AT`) those of the page's own come first, so a pick is carried
  to one of them: `fr-CA` for a page that says so, `es-419` for a Mexican one. The country is
  the page's, else the browser's for that language, else the language's likeliest. Norwegian is
  `no` in Claude's list and `nb` in Microsoft's. A page in a language that Claude has no voices
  for starts with those of the browser's first language that has some, else the English ones. `yue`
  and `arz` are languages of their own, only for a page that says it is in one.
- **No `language` is sent.** Claude's page adds one only when the account has set a language;
  otherwise it names the voice alone, for a voice of another language too. [static] The English
  voices all read Hebrew in one and the same voice. [heard]
- **The text:** a WebSocket to `/api/ws/text_to_speech/text_stream`, which names the
  organization, the voice and the backend (`claudeai-speech`). It takes the text as JSON
  (`text_chunk`, then `close_stream`) and gives Opus sound as binary messages and
  `speech_complete` at the end; a close code of 4421 says the backend is not known.
  [static, run against a stand-in server]
- **Several organizations that chat:** an account can have one's own and an employer's, and
  the text must not go out under the wrong one. claude.ai keeps the one used last in the
  cookie `lastActiveOrg`, so that one cookie is asked for, only then, and compared with
  the account's list. When it names none of them, no text is sent. [run, with a stand-in server]
- **Words come without times**, so they are placed by the sound alone.
- **Where no gender is stated**, any grown-up voice of Microsoft's in the same `lang` reads
  on, then one in the same language.
- **Failures:** signed out (401 or 403), refused, a check that this is a person, the
  account's limit, a connection that breaks, sound that can't be decoded. Silence
  ends after 5 seconds. No check is ever answered or worked around.
- **A sign-in that ended** (a text answered with 401 or 403, or a list that couldn't be read
  for that) takes the service's voices away from the next reader on, and the box says to sign
  in (`VoiceLists::sign_in_ended`). The reader that is open keeps them: Edge pauses when the
  voice in use leaves its list, and there a Microsoft voice is just reading on. The kept pick
  stays, and is in use again from the second page after the user signed in.
  [run, with stand-ins for both]
- **The user is told**, once for each time a sign-in ends: "Your Claude sign-in has expired. A
  Microsoft voice reads on." with a "Connect" button, which opens the site's sign-in page
  (`voices/edge/sign_in/sign_in_notice.h`). It is one of Edge's own toasts
  (`ToastController`, in the window of the page being read), registered under an id of ours. It stays for 20 seconds, or
  for an hour when its window is not in front as it appears. With only InPrivate windows open, no
  window has the profile that is to sign in, so it says to do that in a normal one instead. The next text is asked for before the last one has ended, so the
  toast can come a few seconds before the other voice does. It has a feature bit of its own
  (`kSignInNotice`): a build where a toast's address is missing reads as before, without the
  toast. [static, run]
- **Whose account it is** is never asked: every text and every list goes out with the sign-in
  Edge has at that moment. Only the list is remembered (`voice_lists/known_list.rs`), so it is
  asked for again as a reader or a voice box opens: an account's after five minutes, for the
  user may be somebody else by then; after five seconds while nobody is signed in; after a
  minute when it failed otherwise, which takes no voices away.
- **Tests never sign in:** they run against stand-in servers.

## Edge chooses voices by itself

With nothing saved Edge takes the first `remote` voice whose locale equals the
browser's, else Aria or Xiaoxiao, else the first `remote` one in the page's
language. [static, run] So one of our voices comes after Microsoft's last
online voice of the same `lang`, letter for letter, and where Microsoft has none
there is none of ours. That also covers being offline, data protection and
Microsoft's voices being turned off. A service's voices stay together by name, behind
the last of Microsoft's voices that any of them has to follow: sorted in by accent,
Polaris left its place for the top once it was known to be British, and seemed gone.

- **A row is one line: name · gender · the service's own words · accent**, as `Capella ·
  Female · Serene · Higher voice · British Accent`, a part nobody states left out, and the
  rows of a service by name. That is the wording of Code Walkthrough's list, which Avi
  picked. It doesn't say whose voice it is, which the box's "Provider" list does by the
  company (Anthropic for Claude's, OpenAI for ChatGPT's, with their marks), nor the
  language, as only voices of one are listed, nor "multilingual", which no server says.
  The names of Claude's end with theirs all the same, with the country where it has one: Edge
  knows a voice by its name alone, and those of many languages share one. The box's script
  makes its "Language" field of that and leaves it out of the rows.
- A voice is listed **once**, under its own English locale, on every page, and one that
  reads any language (`readsAnyLanguage` in the voice table) is listed under the page's.
  What it reads is the text's language, and so is the Microsoft voice that reads on when
  the service fails.
- Edge shows a voice by either of `name` and `voiceURI` (the box lists the second and
  marks the current one by the first), so they are one text. Each of ours **ends with its
  service's invisible tag** (`Service::name_tag`), which keeps the names unique and tells
  the box whose it is.
- The pick is saved per page language in the profile's Preferences,
  `read_aloud.speech_preferences`. A pick of ours is accepted on a page of any language
  (an English-labelled voice on a Hebrew or French page was saved and spoke). [run]
- **A saved pick is put back only when the voice is of the page's language**: Edge's script
  compares the first parts of the two tags (`isVoiceCompatibleWithLanguage`, behind its
  feature `isReadAloudReliabilityImprovementsEnabled`), and gives a page whose pick doesn't
  match one of the page's language, with the reason `VoiceLanguageMismatch`. [static] So a
  Microsoft voice of another language, picked by its language in the box, lasts for that
  page.
- **If the voice in use leaves the list, Edge picks one of Microsoft's and saves it
  over the user's pick.** [run] Right when the switch goes off, wrong when only the
  DLL is replaced.

## Two starts in one block freeze Edge's script

Whenever Edge's script starts anew in the middle of a block (another voice or speed,
Play), it cuts what was read off its own copy of the text, in place. It takes a whole
copy again only when it highlights a word, and it ignores words until `start` came.
Two starts before that cut twice, and once nothing is left `continueReading` calls
itself for ever and the tab hangs. [static, run] Edge does this to itself, with two
quick picks of Microsoft's voices for example. [run] The time a voice takes to answer
is the time it can happen in, so:

- `start` and the first word are told as soon as a text of ours is spoken, before
  any sound. The bar then shows Pause at once, too.
- When a voice in use leaves the list, Edge starts the block with another one, and
  again 550 ms later for its speed. So the switch pauses the reader first.
- The reader is paused with the message its own button sends (`ReadOutLoud_Pause`).
  It keeps its place then; an `error` sends it back to the top. [static, run]

## The switch, and a DLL that comes and goes

An open reader has its script already, so the DLL runs one beside it:
`WebContents` → its `LearningToolsHelper` (`SupportsUserData::GetUserData`) → the
`ReadAloudManagerImpl` at `+0x78`, whose `+0x140` is the kind of page. Every page
shown in a tab, of every window and profile, is reached: all the frames of a web
page, the viewer's frame of a PDF (world 4 in both), the main world of the reading
view. [run]

| | in the readers | what is being said |
|---|---|---|
| on | our script, as in front of Edge's | |
| one service off, another on | that service's voices leave the list; the reader pauses only if one of them was picked | ends only if it is one of them |
| the last service off | the reader pauses if one of our voices was picked, and they leave the list | ends if it is one of them; the speaker's threads and window go too, once the two switches of the box's lists are off as well |
| a switch of the box's lists | nothing: they are in the box alone | goes on, on another device for the one of the audio output |
| the DLL leaves | the voices stay listed, and speaking with one pauses the reader | ends |
| the DLL comes back | they get the new token, and Play goes on where it stopped | |

- **A page in the back/forward cache is not reached**, so our script takes itself out
  as the page goes there (`pagehide`). Edge asks for its script again when such a page
  is read, and ours comes with it. [run] On a restored page Edge's bar keeps showing
  Pause, whatever the reader does, without the DLL as well. [run]
- **The scripts are run without a callback.** A sleeping tab answers when it wakes,
  and a callback into a DLL that is gone by then crashes Edge. [run] Instead the DLL
  gives the readers a quarter of a second before the hooks go: a text marked before
  that would reach Edge's own `SpeakNow`, and be read by Windows.
- Nothing of the DLL stays with Edge afterwards: scripts and strings are on Edge's
  heap, and no utterance names our engine any more. A DLL that Edge still holds
  something of (another feature's callback, a detour that is running) pins itself, or
  the panel would free it.

**An Edge bug that shows more with our voices**: the pane is kept while it is hidden
and only gets the `selected` attribute anew, which does nothing to an option that was
picked before. After reading in two languages it shows the voice at the place of the
last pick, and as the list is longer for some languages than for others, that can be
one of a third language. The voice that reads and the saved picks are right. [run]

## The voice box and its lists

"Voice options" is a page of Edge's own, `edge://read-aloud-bar/pane`, in a bubble under
the bar (`ReadAloudSettingsBubbleView`, its `WebView` at `+0x838`). Its element
`voice-options-pane` holds a plain `<select>` in an open shadow root. Ours go around it:
the providers are listed once, in `crates/split-core/src/voice_providers.rs`, with their
logos, and `voice_providers/box/picker.js` puts the lists there, styled by the `box.css` beside
it. No other page can have that address, so the script reaches no site. [static, run]

Each list has its own reason to be there, and none needs another:

| list | there with | feature bit |
|---|---|---|
| "Provider", above the voices | the switch of any service | `kVoiceProviders` |
| "Language", between the two | a provider whose voices are each of one language: Anthropic, and Microsoft with the switch "Microsoft voices by language" | `kVoiceProviders` |
| "Audio output", under the voices | the switch "Audio output for Read Aloud" | `kAudioOutput`, and `kVoiceProviders` for the box |

With all of these switches off the box is Edge's own. Both switches also need the bit of
Google's voices, for the box tells the DLL everything by a marked text.

**An Edge without a window is not told of a switch**, so a reader or a box that opens has
everything catch up first (`CatchUpWithSwitches`), a box that Edge kept hidden too. [run]

- **When it runs:** as the page asks for its handler
  (`ReadAloudUI::CreateReadAloudPageHandler`, its elements are there by then), when a
  switch changes, and with nothing to list as the DLL leaves. Edge keeps the page while the
  box is hidden, so it is reached then too. [run]
- **The other providers' voices are disabled**, and CSS takes the disabled ones out of sight.
  Hiding alone is not enough: the arrow keys pass over what is not displayed, but a letter
  typed on the closed list picks any enabled option, seen or not. Edge fills its list anew at
  times; an observer sorts it again before anything else can happen. [run]
- **Choosing a provider picks a voice of it**, the one last in use from it in that page,
  else its first: the script selects it in Edge's list and sends `change`, which Edge
  takes as a pick. [run] Edge's own starts with other languages, so without a last one it
  waits for a pick, as a provider with no voices yet does. A hidden option of ours, "Choose
  a voice", is the one selected then. A provider with nothing in use is not kept: a box
  that opens again shows the voice in use, which is what Edge's own
  `voiceOptionsPaneState` says, watched through the element's `$fastController`. Edge keeps
  the box's page when the bar is closed. [run]
- **A "Language" field stands between the two for Claude**
  (`Service::has_language_list`, `box/language_field.js`), as each of its voices is of one language.
  Google has the same voices for every language, and ChatGPT states none. It shows the language of the voice
  in use; another one puts its first voice in use. It is a text box that completes from a
  popover of ours, for a `select` can't be typed into and a `datalist` opens a window of
  Edge's own, which looks like none of the others. Text that is no language picks nothing. The
  names are in Edge's own language: `Intl`'s default in the box and in the reader, where
  `navigator.languages` is what sites are told. [run]
- **Microsoft's voices have that field with a switch of their own**, off by default. Edge's
  script sends the box each voice of `getVoices()` as `uri`, `name` and `lang`
  (`voiceOptionsPaneState.supportedVoices`) [static], so the language comes from the first
  part of the `lang`, Windows' own voices included, and its name from `Intl.DisplayNames`. The
  field starts with the language of the voice in use, and that is the page's (below). Another
  language puts the voice last
  used of it in use, or else an online one, first of a country in `navigator.languages`, for
  Windows' sound worse. A voice whose `lang` is none is listed under "Other". With no service
  on there is no "Provider" list above the field. [run]
- **The height** is two things in Edge: the `WebView`'s preferred size, from
  `GetLayoutConstant(0x23)`, and the bounds `CreateAndShowReadAloudSettingsBubbleView` is
  given each time, so both grow. An open box follows a larger preferred size by itself, at
  the wrong end of the bar, and a smaller one not at all; it gets its bounds after that.
  The page
  can't change either, so what it takes out of the box leaves a gap until the DLL is told
  (`FitVoiceBox`). [run]
- **An open box keeps its place** through `BubbleDialogDelegate::GetBubbleBounds`
  (`0x2fa5090`), which `SizeToContents` asks each time Edge fits a bubble again: on a change
  of theme, of size or of the window's place. It goes by the anchor, the start of the bar,
  while `CreateAndShow...` sets bounds of its own, so Edge's own box jumps to that end when
  the theme changes. `box_place.h` keeps the change between the two as the box is shown and
  adds it to each later answer; a box already open as the DLL is loaded is taken
  where it stands. [run]
- **Edge shows the box, then moves it into place**: a new one at the wrong end of the bar
  (without us too), a kept one where it was left, which after a swap of the DLL is that
  end as well. Its window is cloaked while Edge shows it (`core/cloak.h`), so no frame of
  it is drawn there. [run]
- **The line under the voices** has Edge's link, "Learn how to add more voices"
  (`.add-more-voice-container`), while Microsoft is the provider, as it is with no service on,
  for that is whose voices it is about, and the button "Connect" (below) for a provider nobody
  is signed in to, or the row that says who is. The line and the gap above it
  are 27 px, the row and its gap 40 (`UnderVoices`), so the script tells the DLL what the box shows each time that changes
  (`voice_providers/box_layout.rs`): by a marked preload like a reader's (`script_note.h`), whose
  text also names the box. As a box opens, Edge
  has its page show the voice of Edge's own last pick for some 10 ms, so the script waits
  100 ms before it tells the first time; until then the height is a guess from the voice
  that is kept (`LikelyBoxGrowthFor`). [run]
- **"Connect"** (`voice_providers/connect_button.rs`) is there only while the service itself
  says that nobody is signed in (`split_is_signed_out`), whatever cookies there are: one can
  have ended. Until it has answered, and when it can't, the box says "No voices yet" and has no
  button. An answer that comes later is shown in the box that is open (`showAccounts`). A press
  is told by a marked preload too, its text naming the service, and answered from a task of the
  engine's window (`providers/account_press.h`), for a tab in front closes the box: it opens the
  site's sign-in page. Edge+ signs nobody in or out. An InPrivate or Guest window's box has no
  button, and the DLL refuses its note from one. [run, with stand-ins for both sites]
  Google has voices for a visitor too, so there it is a link worded like Edge's own to more
  voices (`add_voices_label`), and the voices stay in the list. [run, signed out at the real site]
- **"Signed in as"** (`voice_providers/account_row.rs`, `account_identity/`) stands there while
  somebody is, with the picture or the initials, and "Switch account". The service is asked as a
  box is shown, at most every 5 s and in memory only: Claude at `/api/account` (`email_address`,
  `full_name`; no picture), ChatGPT at `/backend-api/me` (`email`, `name`, `picture`), Google by Gemini's page (below). The box is
  told in two steps, for the picture comes later, and `null` for an account keeps the room of the
  row until the first answer. Somebody else, or nobody, has the list of voices read anew. When it
  can't be had there is no row, and the voices go on. [run, with stand-ins for both sites]
- **"Switch account"** is told and answered like "Connect". The plain sign-in pages send a user
  who is signed in straight back, so each link is the one the site's own button uses: chatgpt.com's
  login with `account_switch=true` in `next`, and claude.ai's `/logout` that returns to its login
  with `selectAccount=true`, which signs out first. [ChatGPT's: run, up to its form; Claude's:
  static] Google's is `AccountChooser` of accounts.google.com, which goes on to Gemini.
- **Microsoft's rows are worded there**, `Aria · Female · Positive · Confident · English
  (United States)`: the script gives an option a `label`, and leaves its value and text
  Edge's own, which are what Edge saves and compares. They end with the language, as Edge
  lists every one; under the "Language" field with the country alone. Gender and words come
  from Microsoft's two lists (below, `edge_voices`), read once per engine when a reader opens
  with a service or Microsoft's languages switched on, and never written down; until then a row
  is without them. Windows' own voices are in neither list: they keep Edge's wording, but for
  the language under the field. With the audio output alone every row is as Edge has it. When
  the words come, the box that is open only gets them (`showEdgeVoiceDetails`): the script run
  anew would take away what is being typed.
- Escape closes the whole box, so an open list of ours keeps it to itself.
- **Where a hook of the box can't be placed** (`kVoiceProviders`), there is one list with
  everyone's voices, and neither Microsoft's languages nor the audio output.

## The "Audio output" list

The last list of ours, under the voices: Windows' default device, then every active
playback device by the name Windows' settings give it. A pick goes for all voices, ours and
Edge's, and is kept in `%LOCALAPPDATA%\EdgePlus\audio-output.json` (the id of the device;
Rust's `AudioOutput`). It has a switch of its own, off by default, and a feature bit
(`FeatureBitAudioOutput`, 16384), and needs no service. With the switch off there is no
list, and every voice is heard from Windows' default (`split_use_chosen_audio_output`); the
choice stays in the file for when it is on again.

Three kinds of voice are heard from three places:

- **Ours** play in the DLL (`audio/player.rs`), which moves to the chosen device in the
  middle of a sentence, on the beat of the device it is on. 24 changes in nine seconds left
  no silence over 0.7 s and lost no word. [run]
- **Microsoft's online voices** play in the page of an extension that is part of Edge
  (`jdiccldimpdaibmpdkjnbmckianbfold`). Edge has a preferred output per page:
  `PreferredAudioOutputDeviceManagerImpl::SetPreferredSinkId`, on the IO thread only, by the
  token of the main frame; it moves what is playing. "default" is Windows' default again.
  Its callback is called without a check, so it must not be null. The page is told as it
  asks for its first sound (`RenderFrameHostImpl::CreateAudioOutputStreamFactory`) and at
  each pick. The ids are Windows' own there, not the salted ones that sites see.
  [static, run]
- **Windows' own voices** speak through one `ISpVoice`
  (`TtsPlatformImplBackgroundWorker`), which gets `SetOutput` on its own thread before it
  speaks. They change with the next text, not in the middle of one. The token of a device
  is `...\Speech\AudioOutput\TokenEnums\MMAudioOut\` and Windows' id of it. [static, run]

**What else follows:** a site that speaks with one of Edge's own voices, for that is the
same extension page and the same speech object. A site's other sound doesn't.

**When the DLL leaves,** Microsoft's voices go back to Windows' default at once. [run] They do
so too when the switch goes off, and so do ours, in the middle of a sentence. Windows' voices
go back with their next text then, but stay on the device after the DLL left, until Edge
restarts or a new DLL speaks with them.

**A device that is gone** gives way to Windows' default, and is used again once it is back,
for the choice is kept. The list follows Windows (`output_watch.rs`, a thread of its own that
sleeps between changes, since the sound service can be slow to answer). [unit tests; no
device was pulled out in a test]

## Edge's own list

- `TtsExtensionEngine::GetVoices` (`0x2f6ae80`) takes the voices of every enabled
  extension that listens to `ttsEngine.onSpeak` and `onStop`, in the order of their
  ids; `TtsControllerImpl::GetVoices` (`0x2fbff10`) puts Windows' own first. Both
  run anew at every request. [static]
- `TtsControllerImpl` `+0xE8` says that remote voices are **allowed**:
  `OnNetworkChanged` (`0x30c16f0`) sets it for ethernet, Wi-Fi, Bluetooth and an
  unknown connection and clears it for mobile data and none, and they are dropped
  while it is clear. It is not the data-protection block, as this page once said.
  That one is the fifth argument of the engine's `GetVoices`
  (`EdgeIsDlpProtectedForConnectedServices`), and then no engine is asked. [static]
- A page keeps the list it was sent until `VoicesChanged` (`0x302e300`) sends
  another. [static, run]
- **Microsoft's extension has three voice lists**: the 321 in its manifest, which a
  new profile sees, and one from each of its two services, either of which replaces
  them later. They differ: Sonia and Ryan are only in the first, Hollie and Oliver
  only in the others. Names are in the voice's own script (`Microsoft הילה Online`)
  in the manifest and the newer service, in Latin letters in the older one. Only
  the services tell a gender. [run]
- **Both services describe a voice** (`VoiceTag.VoicePersonalities`), in other words: Aria is
  "Positive, Confident" in the older and "expressive" in the newer one. The rows use the
  older one's. It answers a bare GET with the key every Edge has; the newer one wants
  `Sec-MS-GEC` and `Sec-MS-GEC-Version` (403 without), and says 429 at times. [run,
  2026-12-29: 309 and 306 voices, all with a gender and words]

## Porting

The three script getters are byte-alike but for the name they look up
(`GetWebReadAloudScript`, `GetPdfReadAloudScript`,
`GetReadingViewLearningToolsScript`), so the signature table finds each through a
call to it; `Pause` and `Resume` differ in the event they name
(`ttsEngine.onPause`, `ttsEngine.onResume`) and its length. The struct offsets are
in `off_speech.h`.

## Driving it in a test

`WM_COMMAND` 40410 to the browser window starts Read Aloud. [static: the jump table
in `BrowserCommandController`; run] Speech is refused until the page has had a
click. Google's sound comes from the browser process, so `--mute-audio` does not
silence it: mute the process's audio session first. Its peak meter still shows the
sound. Windows' own voices play there too, so mute every session of the process, new
ones as they come, on every playback device. The device that is heard is the one with
an active session of the process; a page's sound shows no peak under `--mute-audio`,
but its session is active all the same.

A copy of Edge under another file name plays no sound in its pages, and so
Microsoft's online voices stop after `start`. It does with
`--disable-features=AudioServiceOutOfProcess`, or `AudioServiceSandbox`. [run]

## ChatGPT's voices

They use the same hooks, the same way to ask and the same speaker as Claude's. A site is
a typed value (`Site`, Rust's `service_network::site`), and the generated header gives C++
its origin, so it isn't written twice. ChatGPT has its own switch
(`chatgptVoicesActive`, the last field of the config wire; a shorter file reads as off)
and its own feature bit (`FeatureBitChatgptVoices`, 8192), carried by every signature
that Claude's has.

- **Service:** `POST /backend-api/read-aloud/synthesize?format=mp3`, a text of at
  most 4096 characters in `{"text": ...}`, as the site's own button asks for a reply
  it does not hold. It answers MP3 at a rate nobody knows before it comes
  (`SoundFormat::Mp3OfAnyRate` counts frames). The access token comes from `GET
  /api/auth/session`, as the site's own page gets it. It is held in memory for a minute at
  most and goes to chatgpt.com only. Our copies are wiped (`AccessToken`, `ChatgptAccounts`, C++'s
  `SecretText`); those Edge makes to send it are Edge's. It has no `Debug` and is in no log. A text answered with 401 has the token looked up once more. No
  chat message, no conversation, no proof-of-work, no check
  worked around; 401, 403, 429 and a check each end the request, and a Microsoft
  voice reads on. [static, run against a stand-in server]
- **The voice of a text:** the site names none: the server reads in the one set in the
  account (`voiceName`). [static] One in the address changes nothing: all voices sound
  the same. [heard, 2026-12-29] One beside the text was tried too, and nothing showed
  that it is heeded. Only the older `GET /synthesize` takes a voice, and it reads a
  message of a chat, never a free text. [static] So Edge+ sets the picked voice in the
  account before a text, as the site's own voice settings do: `PATCH
  /backend-api/settings/account_user_setting?feature=voice_name&value=<id>` with
  `ChatGPT-Account-ID` (`account.id` of the session). [static] That is the voice of the
  user's ChatGPT everywhere, and the panel and `docs/PRIVACY.md` say so. It is sent when
  another voice is picked and with each new access token (a minute), as the user may
  change it in ChatGPT. One change is sent at a time and none is aborted with its text:
  one given up could still land after the next. When it is refused, the text is not read
  in the wrong voice: a Microsoft voice reads on.
- **Voices:** `GET /backend-api/settings/voices`, once the switch is on and a list is
  needed, kept for the process and, for the next start, in
  `%LOCALAPPDATA%\EdgePlus\chatgpt-voices.json` (ids, names, descriptions, accents; not
  which one is set). Until a first list has arrived there are no voices and the provider
  says so in the box. The switch going off ends the reading and then deletes the file.
- **No gender:** the service sends none, so a voice that can't read is replaced by a
  Microsoft voice of the same language.
- **The mark** of a text names its service first (`google-`, `claude-`, `chatgpt-`; Rust's
  `Service::mark_prefix`), then the voice's id, so that Google's `orbit` and ChatGPT's
  `orbit` are two marks and no id can name a voice of another provider. ChatGPT's id
  goes to Rust as text (`UtteranceView::service_voice`) and is checked there; the others
  go by number.
- **The list in the page:** it differs by profile, so a reader's script is made for the
  profile of its tab (`RunInReaders` takes a function of the profile), once at the first
  reader with the switch on from the saved list, and again for the readers of a
  profile when its own list has been read.
- **Tests never sign in:** they run against a stand-in server.

## Gemini's list of Google's voices

Google's speech needs no sign-in. Only the full list of its voices is asked for at
gemini.google.com with the profile's sign-in, by the path ChatGPT's list takes
(`split-core`'s `google/voice_call.rs` and `voice_lists/`, `split-native`'s `voice_lists/`).

- **The call:** `ehqUIc` (`GetAvailableVoices`) with a language as its argument, `["en"]`, or
  `["en", true]` for every voice, posted to `/_/BardChatUi/data/batchexecute`, one call for
  each language in one request.
  Signed out the server answers status 7, and status 3 for an argument of another shape.
  What the call has to carry (`SNlM0e`, `FdrFJe`, `cfb2h`) is in the HTML of `/app`, which is
  read first. `SNlM0e` is there for a signed-in account only; it goes back to the site and
  nowhere else, and our copies of it are wiped.
- **Signed out** (`google/visitor_voices.rs`) `/app` is there too, without `SNlM0e`, and the list
  comes from the page's own script. The page names one script (`/m=_b` on `gstatic.com`); its address with
  `/m=hhkX1d` has Gemini Live's part, and with `/d=0/` that part alone, 450 KB. It holds ten
  voices as `{name:"orbit",label:"Orbit",description:"..."}`: all but Flare, Glow and Polaris.
  They are in English whatever the page's language, and have no gender. The script is public and asked
  for without cookies. A 200 without `SNlM0e` is what "signed out" means; a redirect or a 429 is not
  (Google's robot check), and is left alone for a minute. When the script isn't where it was, the kept
  list stays. `hhkX1d` is a name of the build: when it goes, look for `label:"Orbit"` in the scripts
  Gemini Live loads. [run, 2027-01-01]
- **Who is signed in** (`google/identity.rs`) is read from `/app` as well: Google's bar is in its
  HTML, and the account's button is a link whose `aria-label` is "Google Account: name (address)", in the
  page's language, around the picture. That the bar is in the HTML was seen signed out, with the
  "Sign in" link in that place; the button itself is known from Google's other pages and was tested
  with a stand-in. Without it the row says "Signed in". The log tells whether a name was found.
- **Several accounts** (`google/account_number.rs`): Google numbers them, and a page of any but the
  first is under `/u/<number>/`. As a box is shown, the last tab at gemini.google.com of the
  profile's regular windows tells which one the user switched to; the page and the call are
  asked for under that number from then on, in memory only. One that is refused is forgotten for the first.
- **Nothing is written:** no voice is picked, no setting saved, no text sent.
- **The language decides the list**, and the words that describe a voice are in it. [run,
  one signed-in account, 2026-12-29]

  | Asked for | Flare, Glow | Lyra, Nova | The other nine |
  |---|---|---|---|
  | `en`, `en-US` | yes | no | yes |
  | `en-GB`, `he`, `fr`, `de`, `es`, `ja`, `ar`, `hi`, or none | no | yes | yes |
  | any, with `true` or a number behind it | yes | yes | yes |

  Each voice is marked with the language that was asked for. The mark before the last says
  which one is the account's voice in use. `en` gives the list of Gemini Live's own picker,
  which leaves two out. Edge+ asks with `true`, so all 13 are listed on every page.
- **Three voices are one outside English.** The speech service says a Hebrew text in one and
  the same voice for Polaris, Flare and Glow, byte for byte, and a French one in Orbit's for
  all three. In English all 13 differ. [run, 2026-12-29]
- **No call states each voice's accent.** Gemini's web app reads its voices from this one
  call alone (`getAvailableVoices` in its GraphQL query `useLiveVoiceChooserQuery`), and
  asks for `name`, `language`, `localizedDisplayName`, `localizedDescription`,
  `playbackExamples`, `conclusionMessage` and `isNew`. [static, build `20261218.13_p0`]
  Looked for in these places too, the first two signed in, the rest signed out, and found in
  none: [run and static, 2026-12-29]

  | Place | What it says |
  |---|---|
  | The call's third argument, `context` | Five settings, none about accents: the first returns no voices, the second words the closing line for a screen reader, the third and the fourth (`2`, `3`) reword the samples ("click" for "swipe") |
  | `en-GB`, `en-AU`, `en-IN`, `en-IE`, `en-CA`, `en-NZ`, `en-ZA` | The same 13 voices, words as for `en` |
  | The apps' own server (`robinfrontend-pa.googleapis.com`, `RobinService`) | Refused (403). Its voice in Gemini for Mac has no field for an accent |
  | The speech service's label of each answer (`28599812`, field 6) | A language that only follows the request, a gender (used for a voice whose list says none) and a code that doesn't sort by accent |
  | The Gemini API's and Vertex's lists | An `accent` field, but a developer's key or sign-in is needed, and their documents name none of the 13 (Puck, Charon) |
  | Cloud Text-to-Speech, Google's help pages and its post on regional voices | None of the 13, or no accent |

  The signed-in answers of the apps' server and of the two developer lists were not seen.
- **The answer for `en-US` names an accent that is another one:** Capella is "British
  Accent · Higher voice" there, and "Serene · Higher voice" for `en` and `en-GB`. [run] So
  English is asked for as both, and the words are joined. Polaris has no words and is
  stated as `en-US` like the rest, though it sounds British: Google says so nowhere.
- **Every other voice is heard instead** (`speech/accent.rs`, `google/voice_sample.rs`):
  today all but Capella. Google's speech service says one text of Edge+'s own with it, about
  60 KB in a second and a half, six voices at a time, and the sound tells whether the R in
  "her" and "bird" is said. The result is kept with the list, so each voice is asked for
  once; until it was heard, the row names no accent. Where the sound lies between the two,
  as Orbit's does, a voice with words is America's, since they would name another accent,
  and one without words gets none. Never write an accent into the code. [run, 2026-12-29]
  The share of 2,300 to 3,300 Hz beside 1,100 to 2,300 Hz, as a logarithm:

  | Voices | Lowest | Highest |
  |---|---|---|
  | Google's Polaris, Capella | -2.61 | -2.60 |
  | Google's other eleven | -8.3 | -3.86 (Orbit) |
  | Microsoft's of Britain, Australia, New Zealand, South Africa | -2.63 | above -2.6 |
  | Microsoft's of the United States, Canada | below -4.2 | -4.15 |
  | Microsoft's of Ireland | -5.5 (Connor) | -3.54 (Emily) |

  Google returns the same bytes every time for the same text and voice. It can't tell
  Australia from Britain, nor Ireland or Canada from the United States. Formants found by
  linear prediction were tried first and took two of Microsoft's American voices for British.
- **Which languages we ask for:** the one Gemini's page states as its own (`TuX5cc`), as
  its picker does, each other that the user prefers in Windows' settings
  (`preferred_languages.rs`), and that of a page being read: its
  reader tells the DLL by a marked preload (`ScriptNote::kPageLanguage`), and the list is
  read once more with it. The kept list's languages are asked for again after a restart.
  A page lists the voices of its own language, or of the first of the browser's that has a
  list. Gemini in Hebrew states `iw`, the code before `he`: both are one language here
  (`LanguageCode`), or each voice would be asked for and listed twice. [run]
- **The server's list is the only one** (`google/voice_list.rs`): no voice is written in
  the code, and a new list replaces the one before. The list is kept in
  `%LOCALAPPDATA%\EdgePlus\google-voices.json` until the switch goes off, and is shown
  offline too. Signed out the visitors' list takes its place. What was heard of a voice that
  only the other list has is kept.
- **Any voice the server names** can be read with: its id goes from the mark to the
  request as it is (`GoogleVoiceId`). A gender the server doesn't state stays unknown.
- **Polaris, Flare and Glow have no description** in any language: the server sends an empty
  text for them, so a row has the gender and the accent that was heard (`Flare · Female ·
  American Accent`). [run]

## The kept pick

Edge saves a pick by the voice's name, per page language, in one profile. Edge+ keeps the last
one itself (`voice-choice.json`, `voice_choice.rs`): an added voice by its id, one of
Microsoft's by its name. The reader's prelude hears the pick as the box sends it
(`ReadOutLoud_ChangeVoice`), and puts it over Edge's own when Edge's script parses its saved
preferences. A pick made in an InPrivate or Guest window is not written, and a kept one never
sends an InPrivate window's text to an account. The prelude is in the readers only with a
service or Microsoft's voices by language on: without either nothing is kept, and Edge's own
saved picks stand.

**A voice for the page.** Edge's script chooses the voice anew each time reading starts, for the
language the browser tells it (`ReadAloud_DetectedLanguage`). That is the one found as the page was
loaded: a site that changes its text in place is still told as the old one. [run] So the prelude has
Edge's own detector look at the text (`detectTextLanguage`, `und` when unsure) and tells Edge's
script that language instead, for every provider. Under "Microsoft voices by language" a Microsoft
pick then stands for one of Microsoft's in the page's language (`edgesVoiceFor`): the one Edge saved
for it if it reads it, else an online one of the page's country. A voice of another language that is
picked lasts until reading starts again. In the box, a change of provider also goes to a voice of the
page's language, not to that provider's last one of whatever language. [run]

Edge's own saved picks are by the whole name, so one for a voice that is worded otherwise
now (a service rewords its voices) is found again by the voice's own name (`voiceRenamed`).

**A picked voice that its service lists no more** gives way to that service's first voice for
the page's language (`voicePicked`); the kept pick stays as it was. ChatGPT reads in the voice
set in the user's account, so its picked voice gives way to that one (`selected` in its list): any
other would change the setting without the user's own pick. Such a text is marked `chatgpt-*`
(`accountVoiceId`, `ChatgptVoiceChoice::SetInAccount`), and then nothing is set at all: the list may
be minutes old, and the user may have set another voice since. When the account's isn't in the list
either, Edge's choice stands. [run, with stand-in servers]

## InPrivate picks

- **Consent is in the voice's name.** A reader told it is InPrivate (`isPrivateWindow`,
  from `PreludeFor`, sent when a voice box is shown: `TellPrivateReaders`) lists the voices
  of an account as `Buttery · Male · regular profile's account`.
  A pick carried over from the regular profile lacks that note, is not in the list, and
  Edge falls back to a Microsoft voice, saving it in the InPrivate profile only. A pick
  made there has the note, and its marks carry `private/` behind the token.
- **The DLL checks it again** (`VoiceEngine::IsUnpickedAccountVoice`): an utterance of an
  InPrivate profile for Claude or ChatGPT without that tag ends as failed and a Microsoft
  voice reads on; no text goes anywhere. A reader that was never told (it was opened and
  not yet refreshed) is refused the same way.
- **Lifetimes.** An InPrivate profile ending (`Profile::MaybeSendDestroyedNotification`)
  stops what it says and nothing more: what is asked belongs to the regular profile and ends with
  it. The regular profile cannot go before the InPrivate one (Chromium destroys the
  off-the-record profiles first).

## Asking a service with the user's sign-in

Claude's and ChatGPT's voices and Gemini's list belong to an account, and the only sign-in is
the one in the Edge profile. Edge+ never copies it: the DLL has Edge's network code make the
request for that profile, and Edge adds the cookies, as it does for its own features. No page,
tab or window is made for it. Until 2026-12-30 a hidden page of the site did this. It is gone:
a page needs a renderer process, scripts that are asked for news every 50 ms, and an owner who
closes it in time.

| Layer | Where | What it does |
|---|---|---|
| What to ask | `split-core`: `claude/`, `chatgpt/`, `google/voice_call.rs` | the requests and what their answers mean |
| How long to wait | `split-core/src/service_network/` | one exchange (a load, a socket or the cookie), its limits, its stop, wiped bytes |
| The crossing | `service_network/boundary.rs`, `voices/edge/network/exchanges.h` | typed orders to the UI thread, typed news back |
| Edge's side | `voices/edge/network/edge_network.h` over `edge/api/network/` | the only code that calls msedge.dll for it |

- **Whose sign-in:** an utterance names its profile, `TtsUtteranceImpl` `+0x8`, a
  `BrowserContext*`. An InPrivate window's voices use the regular profile behind it, never
  another one's: `Profile::IsIncognitoProfile` `0x107cedc` (browser profile type 1; Guest is 2,
  so it has no regular profile and stays without), the original at `OffTheRecordProfileImpl+0xf8`
  (all `GetOriginalProfile` `0xe8d8bf0` does), checked with `Profile::IsRegularProfile`
  `0x107399e` (`account_profile.h`). [static] A profile is asked for only while a browser window
  shows it: its id is an address, which another could have later. For a Guest window nobody is
  asked: it is answered as signed out.
- **A load** (`url_load.h`) is a `network::SimpleURLLoader` over
  `StoragePartitionImpl::GetURLLoaderFactoryForBrowserProcess`. The request names the site as
  its initiator, its site for cookies and its isolation (`site_request.h`), so it is a
  first-party request and the `SameSite` cookies go with it. The server sees
  `sec-fetch-site: same-origin`. It isn't redirected, retried by us or cached, and its
  `Set-Cookie` lines aren't handed over. [static, run]
- **A picture** lies on a server that isn't the site's, so its load has `credentials_mode`
  (`ResourceRequest+0x2e0`) 0, kOmit, and mode no-cors: no cookie goes along or is kept. The server
  sees no origin and no referrer. The bytes are told apart by how they begin (PNG, JPEG, GIF,
  WebP; at most 512 KB) and handed to the box as a `data:` address. [static, run]
- **A WebSocket** (`web_socket.h`) is `NetworkContext::CreateWebSocket`. Edge has nine clients of
  its own for that, and each drops something we need: the net error, the text messages or an
  `Origin` that isn't the address's. So the two mojo interfaces it answers on are implemented
  here. The network service takes only a request of type `kOther` and never a null
  `ClientSecurityState`: a bad message closes the network context of the whole profile. [static,
  run]
- **The one cookie** (`last_organization.h`) is asked for through a `RestrictedCookieManager`,
  which answers for one origin and takes the cookie's name: the network process drops the others
  before it answers. The `CookieManager` of the profile has no such choice, so it isn't used. The
  name and the site are constants in that header, and no function takes another. [static, run]
- **Nothing may outlive its profile**, or Edge crashes as it quits. Every end of a profile goes
  through `Profile::MaybeSendDestroyedNotification` `0x2d75f90` while the profile is still whole,
  an InPrivate window's and Edge's own too, so a detour there (`profile_end.h`) ends what is
  running. It ends as well at the site's switch and before the DLL leaves. [static, run]
- **Nobody waits on the UI thread.** The speaker's threads wait for news in Rust, and an
  exchange that is given up is ended in Edge at once: six that were left hanging would use up
  the connections to the host.
- **A fault in Edge's code** as an exchange is begun or a text is sent turns the account voices off
  for the session (`kNetworkFeatures`), and one as an exchange is ended is only logged; Edge and the
  rest of Edge+ go on. What Edge calls back with later (heads, bodies, messages, the cookie) is not
  guarded.
- **Unloading:** a load, a socket, the cookie's question and the toast are all counted as something
  Edge may still call (`g_liveCallbacks`), and the DLL stays while there is one.
- **What is logged:** the site, Edge's net error and an HTTP status. Never a header, a body, a
  text, a cookie or a token, nor who is signed in.
- **Robot checks:** signed out, claude.ai answered 403 with JSON, chatgpt.com and
  gemini.google.com 200, none of them with a check. [run, 2026-12-30] Should one come, the request
  has failed and a Microsoft voice reads.
