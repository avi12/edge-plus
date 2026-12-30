# Privacy policy

Last updated: 2026-12-30

Edge+ ("the app") is open source software by Avi (<https://avi12.com>).

**The app collects no personal data.** It has no accounts, no analytics, no
telemetry and no crash reporting. It causes network requests for three things
only: to check for a newer version (see *Checking for updates*), which you can
turn off; to have one of Google's, Anthropic's or OpenAI's voices read a page
to you; and to show what Microsoft says of its own voices. The last two happen only
with switches that are off until you turn them on (see *Google voices*, *Anthropic
voices*, *OpenAI voices* and *Microsoft voices by language*).

## What it stores on your device

Only in `%LOCALAPPDATA%\EdgePlus`:

- `settings.json`: which features you turned on, and which themes you chose for
  Windows light and dark mode.
- `edgeplus-config.bin` and the app's own DLL: the same choices, in the form the
  DLL reads.
- `themes\`: the theme files you added, as you added them.
- `app-x.y.z\` and `packages\`: the installed versions of the app, and a newer
  one downloaded and waiting for you to restart into it.
- `google-voices.json`: while Google is on under "Voices for Read Aloud", the voices Google
  has listed (their ids, names, descriptions, genders, accents and the languages
  they were asked for in). It holds nothing of your
  account. The app deletes it when you turn Google off.
- `voice-choice.json`: the Read Aloud voice you picked last while Google, Anthropic or
  OpenAI was on under "Voices for Read Aloud", so that it comes back.
  A pick made in an InPrivate or Guest window is not written.
- `audio-output.json`: the speakers or headphones you picked for Read Aloud, by the ID
  Windows gives them. It is one choice for all windows, so a pick made in an InPrivate
  or Guest window is written too. It stays there while "Audio output for Read Aloud" is
  off, to be used again when you turn it on. It never leaves your device.
- `claude-voices.json`: while Anthropic is on under "Voices for Read Aloud", the last list of
  Claude's voices (their ids, names, genders and languages). It holds nothing of your
  account. The app deletes it when you turn Anthropic off.
- `chatgpt-voices.json`: while OpenAI is on under "Voices for Read Aloud", the last list of
  ChatGPT's voices (their ids, names and the descriptions ChatGPT gives them), so
  that your pick is still there when Edge starts. It holds nothing of your account.
  The app deletes it when you turn OpenAI off.
- `panel.log` and `split-native.log`: a log of what the app did, kept on your
  device for troubleshooting. They never leave it.

## What it touches in Microsoft Edge

The app loads its own library into Edge's browser process and changes how Edge
draws and lays out its interface, in memory. It does not read your browsing
history, passwords or sign-in data. Three features work on a page's text, and only
when you use them. The voices you add under "Voices for Read Aloud" send the text being
read to their company: Google, Anthropic or OpenAI (see *Google voices*, *Anthropic
voices* and *OpenAI voices*).
"Enhanced find" works on the page you are searching, in Edge,
and "Ask Copilot" sends your question and that page's text to Microsoft Copilot
through Edge, under Edge's and Copilot's own terms and settings, not through
this app. The app copies nothing else out of Edge.

When you add a theme from a Chrome Web Store or Edge Add-ons link, Edge
downloads it, as it does any extension. The app only hands Edge the link.

## Google voices

With Google on under "Voices for Read Aloud" (it is off by default), Google's voices are
in the voice list of Edge's Read Aloud. Choosing Google, Anthropic or OpenAI in
the "Provider" list above it picks one of that provider's voices for you. While
you have a Google voice picked and
Read Aloud is reading, the app sends Google, at
`speechs3proto2-pa.googleapis.com`, the text of the page being read and the name
of the voice, and Google sends back the sound. The text goes in parts as the
reading moves along, each a little before it is spoken.

Each request also carries a public key, the same one for everyone, which Google
publishes in its own Gemini page. When the key built into the app stops working,
the app reads that page, on `gemini.google.com`, to find the new one. None of
your text is sent there.

These are ordinary web requests, so Google sees your IP address, under Google's
own privacy policy. They carry no account and no cookies, and nothing else about
you, the page or your Edge. With a Microsoft voice picked, or with Google
off, the app sends Google none of your text.

**The list of voices** is asked for in a hidden page of `gemini.google.com`, while
Google is on and Read Aloud is open. Edge sends that page's requests with your
Google sign-in, as it would if you opened Gemini yourself. The app asks which
voices there are, in Gemini's language, the ones your browser prefers and the
language of a page you read aloud (its two-letter code, once; never for a page in
an InPrivate or Guest window), and nothing else: it changes no setting of your
account and never sees your sign-in.

Google names the accent of hardly any voice. To tell which English each of the others
speaks, the app has Google say three short sentences of the app's own with it, once
for each voice, and listens for the accent on your computer. You don't hear it, no
text of yours is in it, and it carries no account.

The requests use Windows' own network settings. A proxy or VPN that is set only
inside Edge, by an extension for example, does not cover them. Your pick also
applies in InPrivate windows, as it does for Microsoft's voices.

When Google can't be reached, the closest Microsoft voice reads on, and the text
then goes to Microsoft, as with any of Edge's online voices. On the same page the
app tries Google again after five minutes; on another page, or after a reload, at
once. It never works the other way round: when a Microsoft voice fails, nothing
goes to Google.

## Anthropic voices

With Anthropic on under "Voices for Read Aloud" (it is off by default), the read-aloud voices
of claude.ai are in the voice list of Edge's Read Aloud. While you have one of
them picked and Read Aloud is reading, the text of the page being read and the
name of the voice go to Anthropic, the company behind Claude, and Anthropic sends
back the sound. The text goes in parts as the reading moves along, each a little
before it is spoken. With another voice picked, or with Anthropic off, the app
sends Anthropic no text. With Anthropic on, the app also asks claude.ai for the
list of voices, but only while Read Aloud is open (see below).

**It uses your own claude.ai sign-in.** You need to be signed in to claude.ai in
the Edge profile you are reading in. The app asks from inside a claude.ai page in
that profile, so Edge itself adds your sign-in to the request, as it does when you
use claude.ai. The app never reads, keeps or sends your cookies or password. It
does read the ID of your claude.ai organization, which the request has to name,
and does not keep it. Anthropic can link the text to your account, may count it
towards your limits, and handles it under its own privacy policy. If your account
belongs to several organizations that can chat, the app can't tell which one you
have selected, so it sends no text and a Microsoft voice reads.

**It reads the list of voices.** When Read Aloud is open with Anthropic on, and again at
most every five minutes as you open it or its "Voice options", in case you signed in as
somebody else, the app
asks claude.ai for what it hands Claude's own apps as they start, because the list of
voices is part of that answer. The answer also holds details of your account. They
stay inside the hidden page and are dropped there: only each voice's name, ID, gender
and language leave it. That list is kept in `claude-voices.json` (see *What it stores
on your device*), and removed when you turn Anthropic off.

**It opens no tab.** For as long as you use one of these voices, or while the list is
read, the app keeps a hidden page of claude.ai in Edge, one per profile: a small text file of the site,
in no tab and no window, not in your history, and never one of your own claude.ai
tabs. It closes that page five minutes after the last use, when you turn Anthropic
off, when the app leaves Edge and when the window's profile closes. In an InPrivate
window the voice speaks through that window's regular profile, the one it was opened
from and no other: the hidden page lives there, so its sign-in is used as it is and
no credential is copied. The voice list says so ("regular profile's account"). A
voice picked in your normal windows is not carried into InPrivate: text of an
InPrivate window goes to the account only after you choose that voice, or its
provider, in that InPrivate session, and the pick is forgotten with the session. Nothing of the
InPrivate window is kept in the regular profile's history or files, or in the app's
log. A Guest window has no regular profile to use, so it stays without.

**It can stop working, and it is not an official feature.** claude.ai offers this
to its own page only. Anthropic can change or block it at any time, and its
consumer terms do not allow automated access. Whether to turn it on is your own
decision.

When Claude can't read, for example because you are not signed in, a Microsoft
voice of the same language reads on, and the text then goes to Microsoft, as with
Google's voices. The app never sends to Google what Claude could not read, or the
other way round.

## OpenAI voices

With OpenAI on under "Voices for Read Aloud" (it is off by default), the voices of
ChatGPT's read-aloud button are in the voice list of Edge's Read Aloud. While you
have one of them picked and Read Aloud is reading, the text of the page being read
and the name of the voice go to OpenAI, the company behind ChatGPT, and OpenAI
sends back the sound. The text goes in parts as the reading moves along, each a
little before it is spoken. With another voice picked, or with OpenAI off, the
app sends OpenAI no text. With OpenAI on, the app also asks chatgpt.com for
the list of voices, but only while Read Aloud is open (see below).

**It needs your own ChatGPT sign-in.** You need to be signed in to chatgpt.com in
the Edge profile you are reading in. The app asks from inside a chatgpt.com page in
that profile, so Edge itself adds your sign-in to the request, as it does when you
use chatgpt.com. The page's script asks chatgpt.com for the access token of your
session, as the site does for its own read-aloud button, and uses it only for the
requests to chatgpt.com. The token never leaves that page: the app does not read,
keep, log or pass on your cookies, your token or your password. OpenAI can link the
text to your account, may count it towards your limits, and handles it under its
own privacy policy.

**It reads the list of voices.** When Read Aloud is open with OpenAI on, and again as
seldom as claude.ai's, the app asks chatgpt.com which voices your account has and shows each with
the name, description and accent that ChatGPT gives it. It never sends a chat
message. An InPrivate window
asks through its regular profile (below), so it shows that account's voices. A profile that is signed out is never shown the
voices of another account. The list file is removed, together with the temporary
file its saving uses, when you turn OpenAI off. The last list is kept in
`chatgpt-voices.json` (see *What it stores on your device*), and removed when you
turn OpenAI off.

**It sets the voice of your ChatGPT account.** ChatGPT reads every text in the voice
that is set in your account. So when Read Aloud reads in one of these voices, the app
sets that voice in your account, as ChatGPT's own voice settings do, and ChatGPT then
speaks in it everywhere you use it. The app changes no other setting, and the voice
stays set when you pick another provider or turn OpenAI off.

**It opens no tab.** For as long as you use one of these voices, or while a list is
read, the app keeps a hidden page of chatgpt.com in Edge, one per profile: a small
text file of the site, in no tab and no window, not in your history, and never one
of your own chatgpt.com tabs. It closes that page five minutes after the last use,
when you turn OpenAI off, when the app leaves Edge and when the window's
profile closes. In an InPrivate
window the voice speaks through that window's regular profile, the one it was opened
from and no other: the hidden page lives there, so its sign-in is used as it is and
no credential is copied. The voice list says so ("regular profile's account"). A
voice picked in your normal windows is not carried into InPrivate: text of an
InPrivate window goes to the account only after you choose that voice, or its
provider, in that InPrivate session, and the pick is forgotten with the session. Nothing of the
InPrivate window is kept in the regular profile's history or files, or in the app's
log. A Guest window has no regular profile to use, so it stays without.

**It can stop working, and it is not an official feature.** chatgpt.com offers
this to its own page only. OpenAI can change or block it at any time, and its terms
of use may not allow automated access. Whether to turn it on is your own decision.

When ChatGPT can't read, for example because you are not signed in, or the site
asks for a check that you are a person (which the app never answers), a Microsoft
voice of the same language reads on, and the text then goes to Microsoft, as with
Google's voices. The app never sends to one provider what another could not read.

## Microsoft voices by language

With "Microsoft voices by language" on (it is off by default), the "Voice options" of
Read Aloud list the voices Edge has itself by their language. Edge tells the box which
voices there are, their languages and which of them is in use, so the app asks nobody for
that and does not look at the page. The switch changes nothing about where the text
goes: with one of Microsoft's online voices Edge sends it to Microsoft, as it does without
the app.

**What Microsoft says of its voices.** With this switch or another provider's voices
on, the "Voice options" also show the gender and character of Microsoft's voices. The app
reads them from Microsoft's two public lists of voices when Read Aloud opens: once after
Edge started, and once more after all of these switches were off. These are ordinary web
requests, so Microsoft sees your IP address. They carry the key that every Edge has and
Edge's version, and nothing about you, your account or the page. The app keeps the answers
in memory only.

## Audio output for Read Aloud

With "Audio output for Read Aloud" on (it is off by default), the "Voice options" have a
list of your speakers and headphones, by the names Windows has for them. The app asks
Windows for it and nobody else, makes no network request for it, and tells no website.
Your choice is kept in `audio-output.json` (see *What it stores on your device*).

## Checking for updates

With the "Check for updates" switch on (it is on by default), the app reads a
small file (`releases.json`) from this repository's latest release,
<https://github.com/avi12/edge-plus>, when it
starts and every six hours. If it names a newer version, the app downloads that
version's file from this repository's releases. These are ordinary web
requests, so GitHub sees your IP address and a User-Agent naming the app and its
version, under GitHub's own privacy statement. Nothing else about you or your
Edge is sent. With the switch off, the app never contacts GitHub.

## Children

The app does not collect anything from anyone, including children.

## Changes and contact

If this policy changes, the new text and date are published here, in the
source repository: <https://github.com/avi12/edge-plus>. Questions:
<https://github.com/avi12/edge-plus/issues>.
