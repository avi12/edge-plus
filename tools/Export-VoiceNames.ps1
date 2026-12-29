<#
.SYNOPSIS
  Generates app\dll\src\voices\edge\reader\voice_names.g.h: which first names of
  Microsoft's voices are women's and which are men's.

.DESCRIPTION
  When Google can't read, Read Aloud goes on with the nearest Microsoft voice
  (app\dll\src\voices\edge\reader\reader_speech.h), and a page is not told a voice's
  gender. Microsoft's two voice lists tell it: the ones the Microsoft Voices
  extension inside Edge asks for. The names are taken as Edge writes them, so
  Hebrew voices are in Hebrew.

  Two kinds of voices are in neither list and are written out below: those the
  extension carries itself, which a new profile sees until the list was loaded,
  and Windows' own.

  A child's voice is left out: it never stands in for a grown-up's.

  Run it when Microsoft has new voices, and commit the result.

.EXAMPLE
  pwsh tools\Export-VoiceNames.ps1
#>
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

[int] $timeoutSeconds = 20
[int] $lineLength = 80
[string] $namesHeader = Join-Path (Split-Path -Parent $PSScriptRoot) 'app\dll\src\voices\edge\reader\voice_names.g.h'

# What every Edge asks with. Its one home is where the DLL asks the same lists.
[string] $requestSource = Join-Path (Split-Path -Parent $PSScriptRoot) 'app\dll\crates\split-core\src\edge_voices\request.rs'
[string] $edgeKey = (Select-String -LiteralPath $requestSource -Pattern 'EDGE_KEY: &str = "(\w+)"').Matches[0].Groups[1].Value
[string] $edgeVersion = '159.0.4402.78'
[string] $olderList = 'https://speech.platform.bing.com/consumer/speech/synthesize/readaloud/voices/list'
[string] $newerList = 'https://api.msedgeservices.com/tts/cognitiveservices/voices/list'

# The extension's own voices, with their gender from
# https://learn.microsoft.com/azure/ai-services/speech-service/language-support?tabs=tts
[string[]] $bundledWomen = -split 'Amala Denise Elsa Katja Libby Seraphina Sonia Thalita Vivienne'
[string[]] $bundledMen = -split 'Conrad Florian Giuseppe Henri Killian Rémy Ryan Thomas'

# https://support.microsoft.com/windows/appendix-a-supported-languages-and-voices-4486e345-7730-53da-fcfe-55cc64300f01
# (which writes Hortense with a c).
[string[]] $windowsWomen = -split @'
Ayumi Caroline Catherine Hanhan Haruka Hazel Heami Hedda Heera Heidi Helena Helia Helle Herena Hoda Hortense
Huihui Irina Julie Kalpana Katja Laura Linda Maria Paulina Sabina Susan Tracy Yaoyao Yating Zira Elsa
'@
[string[]] $windowsMen = -split @'
Adam An Andika Andrei Asaf Bart Bengt Claude Cosimo Daniel Danny David Filip Frank George Guillaume Hemant Ichiro
Ivan Jakub James Jon Kangkang Karsten Lado Mark Matej Michael Naayf Pablo Pattara Paul Pavel Raul Ravi Richard
Rizwan Sean Stefan Stefanos Szabolcs Tolga Valluvar Zhiwei
'@

# Marked "Child" on the first of the two pages.
[string[]] $children = -split 'Ana Eloise Maisie'

enum VoiceGender {
    Female
    Male
}

# The names already known, each with the one gender it may have.
class NameTable {
    [System.Collections.Generic.Dictionary[string, VoiceGender]] $Genders =
        [System.Collections.Generic.Dictionary[string, VoiceGender]]::new([StringComparer]::Ordinal)

    [void] Add([string] $name, [VoiceGender] $gender) {
        [VoiceGender] $known = $gender
        [bool] $isOther = $this.Genders.TryGetValue($name, [ref] $known) -and $known -ne $gender
        if ($isOther) {
            throw "$name is a woman's name and a man's: the first name alone no longer tells the gender."
        }
        $this.Genders[$name] = $gender
    }

    [void] AddAll([string[]] $names, [VoiceGender] $gender) {
        foreach ($name in $names) {
            $this.Add($name, $gender)
        }
    }

    [string[]] NamesOf([VoiceGender] $gender) {
        [string[]] $names = @($this.Genders.Keys.Where({ $this.Genders[$_] -eq $gender }))
        [Array]::Sort($names, [StringComparer]::Ordinal)
        return $names
    }
}

# The token Edge's native code sends with each request: the time of now, down to
# five minutes, and the key, hashed.
function Get-EdgeToken {
    [OutputType([string])]
    param()
    [long] $ticksPerWindow = [timespan]::FromMinutes(5).Ticks
    [long] $ticks = [DateTime]::UtcNow.ToFileTimeUtc()
    [string] $text = "$($ticks - $ticks % $ticksPerWindow)$edgeKey"
    return [Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData([Text.Encoding]::ASCII.GetBytes($text)))
}

function Read-VoiceList {
    [OutputType([object[]])]
    param([Parameter(Mandatory)] [string] $Address)
    [string] $major = $edgeVersion.Split('.')[0]
    [string] $userAgent = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) ' +
        "Chrome/$major.0.0.0 Safari/537.36 Edg/$major.0.0.0"
    [object[]] $voices = Invoke-RestMethod $Address -TimeoutSec $timeoutSeconds -UserAgent $userAgent
    if ($voices.Count -eq 0) {
        throw 'Microsoft sent an empty voice list.'
    }
    return $voices
}

# The word after "Microsoft" in a voice's name, which is what the script looks up.
function Get-FirstName {
    [OutputType([string])]
    param([Parameter(Mandatory)] [string] $VoiceName)
    return (-split $VoiceName)[1]
}

# The names on lines of the header, in the ASCII that a JavaScript string takes.
function Format-NameLines {
    [OutputType([string])]
    param([Parameter(Mandatory)] [string[]] $Names)
    [System.Collections.Generic.List[string]] $lines = @()
    [string] $line = ''
    foreach ($name in $Names) {
        [string] $escaped = [regex]::Replace($name, '[^ -~]', { param($match) '\u{0:x4}' -f [int][char]$match.Value })
        [bool] $isFull = $line -and $line.Length + 1 + $escaped.Length -gt $lineLength
        if ($isFull) {
            $lines.Add($line)
            $line = ''
        }
        $line = if ($line) { "$line $escaped" } else { $escaped }
    }
    $lines.Add($line)
    return $lines -join "`n"
}

[NameTable] $table = [NameTable]::new()
$table.AddAll($bundledWomen + $windowsWomen, [VoiceGender]::Female)
$table.AddAll($bundledMen + $windowsMen, [VoiceGender]::Male)
foreach ($voice in Read-VoiceList "${olderList}?trustedclienttoken=$edgeKey") {
    $table.Add((Get-FirstName $voice.FriendlyName), $voice.Gender)
}
[string] $query = "Ocp-Apim-Subscription-Key=$edgeKey&Sec-MS-GEC=$(Get-EdgeToken)&Sec-MS-GEC-Version=1-$edgeVersion"
foreach ($voice in Read-VoiceList "${newerList}?$query") {
    # Edge puts the name together itself from this list.
    $table.Add((Get-FirstName "Microsoft $($voice.LocalName)"), $voice.Gender)
}
foreach ($child in $children) {
    [void] $table.Genders.Remove($child)
}

[string[]] $women = $table.NamesOf([VoiceGender]::Female)
[string[]] $men = $table.NamesOf([VoiceGender]::Male)
[string] $header = @"
// voice_names.g.h — generated by tools/Export-VoiceNames.ps1: the first names of
// Microsoft's voices by gender, as a piece of the prelude (reader_prelude.h).
#pragma once
#include <string_view>

namespace edgeplus::voices::reader_prelude {

inline constexpr std::string_view kVoiceNames = R"js(
const women = new Set(``
$(Format-NameLines $women)
``.split(/\s+/));
const men = new Set(``
$(Format-NameLines $men)
``.split(/\s+/));
)js";

}  // namespace edgeplus::voices::reader_prelude

"@ -replace "`r`n", "`n"
[System.IO.File]::WriteAllText($namesHeader, $header)
Write-Host "$($women.Count) women's names and $($men.Count) men's."
