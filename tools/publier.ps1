<#
.SYNOPSIS
Les deux gestes d'une release qui restent à la personne qui la sort : poser le tag, puis publier le brouillon relu.

.DESCRIPTION
Fichier du socle commun : le même dans toutes les applis et dans le dépôt modèle.

Deux appels séparés, chacun confirmé avant d'écrire quoi que ce soit : il faut taper le numéro de version, et la touche
Entrée seule annule.

    .\tools\publier.ps1 -Version 1.4.0              contrôles, tag annoté, suivi du run, brouillon affiché
    .\tools\publier.ps1 -Version 1.4.0 -Publier     contrôle du brouillon et de ses fichiers, publication, relecture
    .\tools\publier.ps1 -Version 1.4.0 -WhatIf      les contrôles seuls, rien n'est écrit
    .\tools\publier.ps1 -Version 1.4.0 -Oui         sans la question de confirmation (console non interactive)

Avant le tag, tout est bloquant : dépôt GitHub lisible par gh, branche par défaut propre et identique à celle de
GitHub, version du dépôt égale à -Version, notes de version complètes, tag absent en local et sur GitHub, check
« tests » réussi sur le commit. Les cases « Avant le tag » de docs/RECETTE.md sont rappelées : le script ne peut pas
les vérifier, c'est à toi. Le tag est posé sur ce commit, écrit en entier ; il n'est jamais déplacé ni supprimé.

Avant la publication : brouillon trouvé, chaque fichier joint accompagné de son .sha256, empreinte recalculée sur le
fichier téléchargé, attestation de provenance vérifiée (gh attestation verify). Une version d'essai
(1.4.0-essai.2, décision 0014) part toujours en préversion ; -Prerelease y envoie aussi une version normale, pour
la tester sans prévenir les utilisateurs.

Dans le dépôt modèle, la version est celle du socle (socle/coeur/Cargo.toml) et les notes sont la section du journal
(docs/MODELE-JOURNAL.md). Dans une appli : tools\version.ps1 et tools\verifier-release.ps1.

.EXAMPLE
.\tools\publier.ps1 -Version 1.4.0 -WhatIf
#>
#Requires -Version 5.1
[CmdletBinding(SupportsShouldProcess)]
param(
    # La version à sortir, sans le « v » : X.Y.Z, ou X.Y.Z-essai.N pour une version d'essai.
    [Parameter(Mandatory)]
    [ValidatePattern('\A\d+\.\d+\.\d+(-essai\.[1-9]\d*)?\z')]
    [string]$Version,

    # Publie le brouillon de cette version au lieu de poser le tag.
    [switch]$Publier,

    # Publie en préversion : jamais « latest », aucune mise à jour proposée aux utilisateurs.
    [switch]$Prerelease,

    # Temps maximal d'attente des runs déclenchés par le tag.
    [ValidateRange(5, 120)]
    [int]$AttenteMinutes = 30,

    # Tient la confirmation pour donnée : sous un PowerShell non interactif, la question ne peut pas se poser.
    [switch]$Oui
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
# Les fonctions héritent de cette préférence ; -WhatIf garde la main, et -Confirm demandé explicitement aussi.
if ($Oui -and -not $PSBoundParameters.ContainsKey('Confirm')) { $ConfirmPreference = 'None' }

$racine = Split-Path -Parent $PSScriptRoot
$tag = "v$Version"
$essai = $Version -match '-essai\.'

# Lance un programme natif (git, gh) ; renvoie ses lignes de sortie, ou lève une erreur avec ce qu'il a dit. Sous
# Windows PowerShell 5.1, une sortie d'erreur redirigée arrêterait le script : on lit son code de retour à la place.
function Lancer([string]$programme, [string[]]$arguments, [switch]$PeutEchouer) {
    $ErrorActionPreference = 'Continue'
    $tout = @(& $programme @arguments 2>&1)
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    $sortie = @($tout | Where-Object { $_ -isnot [Management.Automation.ErrorRecord] } | ForEach-Object { "$_" })
    if ($code -ne 0) {
        if ($PeutEchouer) { return $null }
        $erreurs = @($tout | Where-Object { $_ -is [Management.Automation.ErrorRecord] } | ForEach-Object { "$_" })
        throw "$programme $($arguments -join ' ') a échoué (code $code) : $($erreurs -join ' ')"
    }
    return , $sortie
}

function Verifier([bool]$condition, [string]$quoi) {
    if (-not $condition) { throw "Arrêt : $quoi" }
    Write-Host "  ok  $quoi"
}

# La version du dépôt : celle du socle dans le dépôt modèle, celle de tools\version.ps1 dans une appli.
function Lire-Version {
    $crate = Join-Path $racine 'socle\coeur\Cargo.toml'
    if (Test-Path -LiteralPath $crate) {
        $texte = [IO.File]::ReadAllText($crate, [Text.Encoding]::UTF8)
        $trouve = [regex]::Match($texte, '(?m)^version\s*=\s*"([^"]+)"')
        if (-not $trouve.Success) { throw "Version introuvable dans $crate." }
        return $trouve.Groups[1].Value
    }
    return "$(& (Join-Path $PSScriptRoot 'version.ps1') | Select-Object -Last 1)".Trim()
}

# Les notes de version : la section du journal dans le dépôt modèle, verifier-release.ps1 dans une appli.
function Verifier-NoteDeVersion {
    $journal = Join-Path $racine 'docs\MODELE-JOURNAL.md'
    if (Test-Path -LiteralPath (Join-Path $racine 'socle\coeur\Cargo.toml')) {
        $texte = [IO.File]::ReadAllText($journal, [Text.Encoding]::UTF8)
        $motif = "(?ms)^## $([regex]::Escape($tag))\s*\r?\n(.*?)(?=^## v|\z)"
        $section = [regex]::Match($texte, $motif)
        Verifier ($section.Success -and $section.Groups[1].Value.Trim()) "docs/MODELE-JOURNAL.md a sa section « ## $tag »"
        return
    }
    # Lancer lève une erreur sur tout code non nul : $LASTEXITCODE vaut 0 ici, et seul verifier-release.ps1 le change.
    & (Join-Path $PSScriptRoot 'verifier-release.ps1') -Tag $tag
    Verifier ($LASTEXITCODE -eq 0) 'notes, fiche projet et licences complètes (verifier-release.ps1)'
}

# La release de ce tag, brouillon compris (un brouillon ne se lit pas par releases/tags/<tag>).
function Lire-Release([string]$depot) {
    # Le tri se fait ici, pas dans --jq : Windows PowerShell 5.1 perd les guillemets doubles passés à un programme natif.
    $lignes = Lancer gh @('api', "repos/$depot/releases?per_page=30", '--jq', '.[] | @json')
    $trouvees = @($lignes | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.tag_name -eq $tag })
    if ($trouvees.Count -eq 0) { return $null }
    return $trouvees[0]
}

# Les cases « Avant le tag » de la recette : rien ne les vérifie, elles se relisent au moment où elles comptent.
function Afficher-AvantLeTag {
    $recette = Join-Path $racine 'docs\RECETTE.md'
    $section = $null
    if (Test-Path -LiteralPath $recette -PathType Leaf) {
        $texte = [IO.File]::ReadAllText($recette, [Text.Encoding]::UTF8)
        $section = [regex]::Match($texte, '(?ms)^## Avant le tag[^\r\n]*\r?\n(.*?)(?=^## |\z)')
    }
    if ($null -eq $section -or -not $section.Success) {
        Write-Warning 'Section « Avant le tag » introuvable dans docs\RECETTE.md : relis la recette toi-même.'
        return
    }
    $cases = [regex]::Matches($section.Groups[1].Value, '(?m)^- \[[ xX]\] .*(\r?\n {2,}\S.*)*')
    Write-Host ''
    Write-Host 'Avant le tag (docs\RECETTE.md) : as-tu fait tout ceci ?'
    foreach ($case in $cases) { Write-Host "  $($case.Value.TrimEnd())" }
    Write-Host ''
}

# Une touche Entrée ne publie rien : la confirmation est le numéro de version, tapé en entier. -Oui et -Confirm:$false
# passent la question (la préférence vaut alors « None »).
function Confirmer-Version([string]$geste) {
    if ($ConfirmPreference -eq 'None') { return $true }
    try { $saisie = Read-Host "$geste. Tape $Version pour confirmer (Entrée seule annule)" }
    catch { throw 'La question ne peut pas se poser ici : relance avec -Oui.' }
    if ("$saisie".Trim() -ceq $Version) { return $true }
    Write-Host 'Annulé : rien n''a été écrit.'
    return $false
}

function Poser-Tag {
    [CmdletBinding(SupportsShouldProcess)]
    param([string]$depot, [int]$attente)
    Write-Host "Contrôles avant le tag $tag"
    $branche = (Lancer gh @('api', "repos/$depot", '--jq', '.default_branch'))[0]
    $courante = (Lancer git @('rev-parse', '--abbrev-ref', 'HEAD'))[0]
    Verifier ($courante -eq $branche) "branche courante : $courante (attendue : $branche)"
    Verifier ((Lancer git @('status', '--porcelain')).Count -eq 0) 'aucune modification en cours'
    $null = Lancer git @('fetch', '--quiet', 'origin', $branche)
    $sha = (Lancer git @('rev-parse', 'HEAD'))[0]
    $distant = (Lancer git @('rev-parse', "origin/$branche"))[0]
    Verifier ($sha -eq $distant) "$branche local identique à GitHub ($sha)"
    $versionLue = Lire-Version
    Verifier ($versionLue -eq $Version) "version du dépôt : $versionLue"
    Verifier-NoteDeVersion
    Verifier ($null -eq (Lancer git @('rev-parse', '--quiet', '--verify', "refs/tags/$tag") -PeutEchouer)) "tag $tag absent en local"
    Verifier ($null -eq (Lancer gh @('api', "repos/$depot/git/ref/tags/$tag") -PeutEchouer)) "tag $tag absent de GitHub"
    $tests = @(Lancer gh @('api', "repos/$depot/commits/$sha/check-runs?per_page=100", '--jq', '.check_runs[] | @json') |
            ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.name -eq 'tests' } | ForEach-Object { "$($_.conclusion)" })
    Verifier ($tests.Count -gt 0 -and @($tests | Where-Object { $_ -ne 'success' }).Count -eq 0) "check « tests » réussi sur $sha"

    Afficher-AvantLeTag

    if (-not $PSCmdlet.ShouldProcess("$depot, commit $sha", "Poser et pousser le tag $tag")) { return }
    if (-not (Confirmer-Version "Poser et pousser le tag $tag sur $sha de $depot")) { return }

    $null = Lancer git @('tag', '-a', $tag, '-m', "Version $Version", $sha)
    $null = Lancer git @('push', 'origin', "refs/tags/$tag")
    Write-Host "Tag $tag poussé sur $sha. Suivi des runs (au plus $attente min)."

    # Les runs du tag : ceux dont head_branch est le tag, sur son commit (les runs de la branche ont le même SHA).
    $limite = (Get-Date).AddMinutes($attente)
    $premier = $null
    while ($true) {
        $runs = @(Lancer gh @('api', "repos/$depot/actions/runs?head_sha=$sha&event=push&per_page=50", '--jq', '.workflow_runs[] | @json') |
                ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.head_branch -eq $tag })
        if ($runs.Count -gt 0 -and $null -eq $premier) { $premier = Get-Date }
        $enCours = @($runs | Where-Object { $_.status -ne 'completed' })
        # 30 s après le premier run vu, tous les workflows du tag ont eu le temps d'apparaître.
        if ($null -ne $premier -and $enCours.Count -eq 0 -and ((Get-Date) - $premier).TotalSeconds -ge 30) { break }
        if ((Get-Date) -gt $limite) {
            throw "Runs du tag pas terminés après $attente min. Le tag reste en place ; suivi : gh run list --repo $depot --branch $tag"
        }
        Start-Sleep -Seconds 15
    }
    foreach ($run in $runs) { Write-Host "  $($run.name) : $($run.conclusion)  $($run.html_url)" }
    $echecs = @($runs | Where-Object { $_.conclusion -notin @('success', 'skipped', 'neutral') })
    if ($echecs.Count -gt 0) {
        throw 'Un run du tag a échoué. Le tag reste en place (on ne le déplace pas) : correctif par une PR, puis le numéro suivant.'
    }

    $release = Lire-Release $depot
    if ($null -eq $release) { throw "Aucune release trouvée pour $tag après des runs réussis." }
    Write-Host "Brouillon : $($release.html_url)"
    foreach ($fichier in $release.assets) { Write-Host ("  {0}  {1:N0} octets" -f $fichier.name, $fichier.size) }
    Write-Host "Relis-le, puis : .\tools\publier.ps1 -Version $Version -Publier"
}

function Publier-Release {
    [CmdletBinding(SupportsShouldProcess)]
    param([string]$depot, [bool]$forcerPreversion)
    Write-Host "Contrôles avant la publication de $tag"
    $release = Lire-Release $depot
    Verifier ($null -ne $release) "release $tag trouvée"
    Verifier ([bool]$release.draft) 'elle est encore en brouillon'
    $noms = @($release.assets | ForEach-Object { $_.name })
    $livres = @($noms | Where-Object { $_ -notlike '*.sha256' })
    Verifier ($livres.Count -gt 0) "fichiers joints : $($noms -join ', ')"

    $dossier = Join-Path $racine ".work\publier\$tag"
    if (Test-Path -LiteralPath $dossier) { Remove-Item -LiteralPath $dossier -Recurse -Force -WhatIf:$false }
    $null = New-Item -ItemType Directory -Path $dossier -Force -WhatIf:$false
    $null = Lancer gh @('release', 'download', $tag, '--repo', $depot, '--dir', $dossier)
    foreach ($nom in $livres) {
        Verifier ($noms -contains "$nom.sha256") "$nom a son .sha256"
        $attendu = ([IO.File]::ReadAllText((Join-Path $dossier "$nom.sha256")).Trim() -split '\s+')[0]
        $calcule = (Get-FileHash -LiteralPath (Join-Path $dossier $nom) -Algorithm SHA256).Hash
        Verifier ($calcule -eq $attendu) "empreinte de $nom recalculée : $($calcule.ToLowerInvariant())"
        $null = Lancer gh @('attestation', 'verify', (Join-Path $dossier $nom), '--repo', $depot)
        Verifier $true "attestation de provenance de $nom"
    }

    $preversion = $essai -or $forcerPreversion
    $action = if ($preversion) { 'Publier en préversion (aucun utilisateur prévenu)' } else { 'Publier : les utilisateurs seront prévenus' }
    if (-not $PSCmdlet.ShouldProcess("$depot, release $tag", $action)) { return }
    if (-not (Confirmer-Version "$action ($depot, release $tag)")) { return }

    $options = @('release', 'edit', $tag, '--repo', $depot, '--draft=false')
    if ($preversion) { $options += '--prerelease' }
    $null = Lancer gh $options

    # GitHub agit avec un délai, relectures de plus en plus espacées.
    $delais = 5, 10, 15, 30
    foreach ($delai in $delais) {
        Start-Sleep -Seconds $delai
        $publiee = Lire-Release $depot
        $derniere = if ($preversion) { $null } else { (Lancer gh @('api', "repos/$depot/releases/latest", '--jq', '.tag_name') -PeutEchouer) }
        # @() : sorti d'un « if », un tableau d'un seul nom redevient une chaîne, et [0] n'en rendrait que la première lettre.
        $latestOk = $preversion -or @($derniere)[0] -eq $tag
        if ($null -ne $publiee -and -not $publiee.draft -and $latestOk) { break }
        Write-Host '  GitHub ne la montre pas encore publiée, nouvelle lecture…'
    }
    if ($null -eq $publiee -or $publiee.draft -or -not $latestOk) {
        throw "Publication demandée, mais toujours pas lue publiée. Ne republie pas : vérifie avec « gh release view $tag --repo $depot »."
    }
    Verifier $true "release $tag publiée$(if ($preversion) { ' en préversion' } else { ', releases/latest pointe sur elle' })"
    Write-Host $publiee.html_url
}

Push-Location -LiteralPath $racine
try {
    $depot = (Lancer gh @('repo', 'view', '--json', 'nameWithOwner', '--jq', '.nameWithOwner'))[0]
    Write-Host "Dépôt : $depot ($racine)"
    if ($Publier) { Publier-Release $depot $Prerelease.IsPresent } else { Poser-Tag $depot $AttenteMinutes }
}
finally {
    Pop-Location
}
