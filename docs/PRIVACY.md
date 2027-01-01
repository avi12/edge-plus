# Privacy policy

Last updated: 2026-12-31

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
  OpenAI was on under "Voices for Read Aloud", or "Microsoft voices by language" was on, so
  that it comes back.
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
history, your passwords or your sign-in cookies. For voices you turn on it does use a few values
of your accounts, such as an access token or the ID of an organization, and sends each only to the
site it came from (see *Google voices*, *Anthropic voices* and *OpenAI voices*). Three features work
on a page's text, and only when you use them. The voices you add under "Voices for Read Aloud" send the text being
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

**The list of voices** is asked for at `gemini.google.com`, while Google is on and
Read Aloud is open. The app has Edge's own network code ask, for the Edge profile you
read in, so Edge adds your Google sign-in, as it does when you open Gemini yourself. The
answers come to the app inside Edge. It reads Gemini's page for the values the question
has to carry, and asks which
voices there are, in Gemini's language, the ones you prefer in
Windows' settings and the language of a page you read aloud (its two-letter code, once; never for a page in
an InPrivate or Guest window), and nothing else: it changes no setting of your
account, and never sees your cookies or your password.

You don't need to be signed in. Without a sign-in the app reads the fewer voices that
Gemini offers everyone from a script of that page, which lies on Google's `gstatic.com`
and is asked for without cookies. "Sign in to Google to add more voices" opens
Google's own sign-in page in a tab, and only when you press it.

**It shows which Google account that is.** As you open "Voice options" the app reads
Gemini's page again and shows you the name and the picture of the account that is signed in. The
page also has its email address, which is not shown: the app uses it to notice that it is another
account. The picture is asked for where the page says it lies, without cookies. All of it
stays in the app's memory and is never written down, logged or sent anywhere. With several Google
accounts the app asks as the one of the Gemini page you have open: it looks for such an address among your
tabs as you open "Voice options", never in an InPrivate window, and keeps only the number Google gives
the account. "Switch account" opens Google's own page for that in a tab.

Google names the accent of hardly any voice, and to a visitor no gender. To tell which
English each of the others speaks, and its gender, the app has Google say three short sentences of the app's own with it, once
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
the Edge profile you are reading in. The app has Edge's own network code ask claude.ai
the way the site's own page does, and Edge adds your sign-in to the request, as it does
when you use claude.ai. The app never sees the cookies of your sign-in or your password. It
does read the ID of your claude.ai organization, which the request has to name,
and does not keep it. Anthropic can link the text to your account, may count it
towards your limits, and handles it under its own privacy policy.

**It reads one cookie, and only when it has to.** If your account belongs to several
organizations that can chat, your own and an employer's for example, the text must not
go out under the wrong one. claude.ai notes the one you used last in a cookie,
`lastActiveOrg`. The app asks Edge for that cookie by its name, and gets no other. It
holds an ID and nothing you could sign in with. The app compares it with your
organizations and does not keep it. When it names none of them, no text is sent and a
Microsoft voice reads. With one organization the cookie is never read.

**It reads the list of voices.** When Read Aloud is open with Anthropic on, and again at
most every five minutes as you open it or its "Voice options", in case you signed in as
somebody else, the app
asks claude.ai for what it hands Claude's own apps as they start, because the list of
voices is part of that answer. The answer also holds details of your account. The app
takes each voice's name, ID, gender and language from it and drops the rest at once: it is
not kept, logged or passed on. That list is kept in `claude-voices.json` (see *What it stores
on your device*), and removed when you turn Anthropic off.

**It shows which account that is.** As you open "Voice options" the app asks claude.ai who
is signed in, and shows you the name of the account under the voices. The answer also has
its email address, which is not shown: the app uses it to notice that it is another account.
Both are kept in memory only, until Edge closes or you turn Anthropic off: they are not
written down, logged or sent anywhere. "Switch account" beside it opens claude.ai's own page
for that in a tab, which signs you out of claude.ai in that Edge profile first. The app
itself signs nobody in or out.

**It opens no tab and no page by itself.** The requests are Edge's own, like those of its built-in
features: they are in no tab and no window, not in your history, and they touch none of
your own claude.ai tabs. They end when you turn Anthropic off, when the app leaves Edge
and when the window's profile closes. In an InPrivate
window the voice speaks through that window's regular profile, the one it was opened
from and no other: the requests are made for that profile, so its sign-in is used as it is
and no credential is copied. The voice list says so ("regular profile's account"). A
voice picked in your normal windows is not carried into InPrivate: text of an
InPrivate window goes to the account only after you choose that voice, or its
provider, in that InPrivate session, and the pick is forgotten with the session. Nothing of the
InPrivate window is kept in the regular profile's history or files, or in the app's
log. A Guest window has no regular profile to use, so it stays without, and
nobody is asked for it.

**When your sign-in ends while a page is read**, Edge shows a short notice that says so,
with a "Connect" button that opens claude.ai's sign-in page in a tab, and a Microsoft voice
reads on. No tab opens unless you press it. With only InPrivate windows open there is no window
to sign in from, so the notice asks you to do it in a normal one.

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
the Edge profile you are reading in. The app has Edge's own network code ask chatgpt.com
the way the site's own page does, and Edge adds your sign-in to the request, as it does
when you use chatgpt.com. The app then asks chatgpt.com for the access token of your
session, as the site does for its own read-aloud button. It holds the token in memory for
a minute at most, sends it to chatgpt.com and nowhere else, and wipes its own copies. The same
answer holds the ID of your account, which goes along when the app sets the voice (below) and is
kept no longer than the token. The token is
never written to a file or a log, and the app never sees your cookies or your password.
OpenAI can link the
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
stays set when you pick another provider or turn OpenAI off. When ChatGPT no longer has
the voice you picked, the app reads in the one your account is set to and changes nothing.

**It shows which account that is.** As you open "Voice options" the app asks chatgpt.com who
is signed in, and shows you the name of the account and your profile picture; the email
address is used as above. The picture lies where ChatGPT says, often on a server of another
company, which sees your IP address and which picture is asked for; no cookie goes there.
All of it is kept in memory only, until Edge closes or you turn OpenAI off: it is not
written down, logged or sent anywhere. "Switch account" beside it opens chatgpt.com's own
page for that in a tab.

**It opens no tab and no page by itself.** As with Anthropic, the requests are Edge's own, in no tab
and no window and not in your history, and they touch none of your own chatgpt.com tabs. They
end when you turn OpenAI off, when the app leaves Edge and when the window's
profile closes. In an InPrivate
window the voice speaks through that window's regular profile, the one it was opened
from and no other: the requests are made for that profile, so its sign-in is used as it is
and no credential is copied. The voice list says so ("regular profile's account"). A
voice picked in your normal windows is not carried into InPrivate: text of an
InPrivate window goes to the account only after you choose that voice, or its
provider, in that InPrivate session, and the pick is forgotten with the session. Nothing of the
InPrivate window is kept in the regular profile's history or files, or in the app's
log. A Guest window has no regular profile to use, so it stays without, and
nobody is asked for it.

**When your sign-in ends while a page is read**, you get the same notice as for Anthropic,
with a "Connect" button for chatgpt.com.

**It can stop working, and it is not an official feature.** chatgpt.com offers
this to its own page only. OpenAI can change or block it at any time, and its terms
of use may not allow automated access. Whether to turn it on is your own decision.

When ChatGPT can't read, for example because you are not signed in, or the site
asks for a check that you are a person (which the app never answers), a Microsoft
voice of the same language reads on, and the text then goes to Microsoft, as with
Google's voices. The app never sends to one provider what another could not read.

## Microsoft voices by language

With "Microsoft voices by language" on (it is off by default), the "Voice options" of Read
Aloud list the voices Edge has itself by their language. Edge tells the box which voices
there are, their languages and which of them is in use, so the app asks nobody for that. To
start with a voice for the page, the app has Edge's own language detection look at the
page's text, on your device; nothing of the text is kept or sent for it. With the provider
switches it does the same. The switch changes nothing about where the text goes: with one of
Microsoft's online voices Edge sends it to Microsoft, as it does without the app.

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
