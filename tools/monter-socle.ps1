<#
.SYNOPSIS
Lit et monte le socle partagé (crate aria-coeur) dans tous les manifestes Cargo du dépôt ; appelé par le workflow
« Monter le socle ».

.DESCRIPTION
Une appli peut avoir plusieurs crates qui prennent aria-coeur (par exemple appli\ et coeur\) : monter l'une sans l'autre
compilerait deux versions du socle. Ce script lit donc tous les Cargo.toml que git suit, refuse deux versions
différentes, et les monte ensemble.

  Lire     écrit la version commune du socle (X.Y.Z), ou s'arrête si elle manque ou si les crates divergent ;
  Monter   réécrit le tag de aria-coeur dans chaque manifeste, puis relit pour le prouver ; écrit un chemin par ligne ;
  Node     prépare la version de Node.js à installer : .node-version s'il existe, sinon, si .github\workflows\tests.yml
           fixe une version, un .node-version posé à la racine (git ne le suit pas, le workflow ne le commite jamais) ;
           sans l'un ni l'autre, rien : le workflow garde le Node du runner. Écrit d'où vient la version.

Ne touche ni Cargo.lock ni le paquet de l'interface : le workflow s'en charge.

    .\tools\monter-socle.ps1 -Action Lire
    .\tools\monter-socle.ps1 -Action Monter -Vers 2.17.0
#>
[CmdletBinding()]
param(
    # Ce que le script fait (voir la description).
    [ValidateSet('Lire', 'Monter', 'Node')]
    [string]$Action,

    # Dossier du dépôt ; par défaut celui qui est au-dessus de tools\.
    [string]$Depot,

    # Pour Monter : la version à poser, X.Y.Z.
    [string]$Vers
)

# La dépendance sur le socle : la table en ligne ou sur plusieurs lignes, avec son tag vX.Y.Z. Une autre dépendance qui
# porterait le même numéro de tag n'est pas dans cette table, donc n'est jamais touchée.
$motifSocle = '(aria-coeur\s*=\s*\{[^}]*?tag\s*=\s*")v(\d+\.\d+\.\d+)(")'

# Les versions de aria-coeur lues dans un texte de manifeste, dans l'ordre (vide si le tag manque).
function Lire-VersionsDuTexte([string]$texte) {
    return @([regex]::Matches($texte, $motifSocle) | ForEach-Object { $_.Groups[2].Value })
}

# Les manifestes de la liste qui prennent aria-coeur par un tag, avec leur version. Deux versions différentes, ou aucun
# manifeste : une erreur, avant tout changement.
function Lire-Socle([string]$racine, [string[]]$chemins) {
    $socles = New-Object Collections.Generic.List[object]
    foreach ($chemin in $chemins) {
        $texte = [IO.File]::ReadAllText((Join-Path $racine $chemin), [Text.Encoding]::UTF8)
        $versions = @(Lire-VersionsDuTexte $texte | Select-Object -Unique)
        if ($versions.Count -eq 0) { continue }
        if ($versions.Count -gt 1) {
            throw "$chemin prend aria-coeur à deux versions ($($versions -join ', ')) : aligne-les à la main avant de monter."
        }
        $socles.Add([pscustomobject]@{ Chemin = $chemin; Version = $versions[0] })
    }
    if ($socles.Count -eq 0) {
        throw "Aucun Cargo.toml ne prend aria-coeur par un tag vX.Y.Z du dépôt modèle."
    }
    $distinctes = @($socles | ForEach-Object { $_.Version } | Select-Object -Unique)
    if ($distinctes.Count -gt 1) {
        $detail = ($socles | ForEach-Object { "$($_.Chemin) v$($_.Version)" }) -join ', '
        throw "Le dépôt a deux versions du socle ($detail) : aligne-les à la main avant de monter."
    }
    return $socles.ToArray()
}

# Pose la version dans chaque manifeste lu par Lire-Socle, puis relit. Rend les chemins écrits.
function Monter-Socle([string]$racine, [object[]]$socles, [string]$vers) {
    if ($vers -notmatch '^\d+\.\d+\.\d+$') { throw "La version à poser doit s'écrire X.Y.Z (reçu : « $vers »)." }
    $sansBom = New-Object Text.UTF8Encoding $false
    $ecrits = New-Object Collections.Generic.List[string]
    foreach ($socle in $socles) {
        $fichier = Join-Path $racine $socle.Chemin
        $texte = [IO.File]::ReadAllText($fichier, [Text.Encoding]::UTF8)
        $neuf = [regex]::Replace($texte, $motifSocle, { param($m) $m.Groups[1].Value + 'v' + $vers + $m.Groups[3].Value })
        [IO.File]::WriteAllText($fichier, $neuf, $sansBom)
        $ecrits.Add($socle.Chemin)
    }
    $relus = @(Lire-Socle $racine $ecrits.ToArray() | Where-Object { $_.Version -ne $vers })
    if ($relus.Count -gt 0) { throw "La montée à v$vers n'a pas pris dans $($relus[0].Chemin)." }
    return $ecrits.ToArray()
}

# La version de Node.js de l'appli, pour que setup-node la lise dans .node-version (le workflow n'écrit jamais une version
# en dur). Rend d'où elle vient : « .node-version » (déjà là, on n'y touche pas), « tests.yml » (posé à la racine d'après
# la CI de l'appli : seul un numéro 24, 24.1 ou 24.1.0 passe) ou « runner » (aucune, le Node du runner).
function Poser-VersionNode([string]$racine) {
    $fichier = Join-Path $racine '.node-version'
    if (Test-Path -LiteralPath $fichier -PathType Leaf) { return '.node-version' }
    $tests = Join-Path $racine '.github/workflows/tests.yml'
    if (Test-Path -LiteralPath $tests -PathType Leaf) {
        $texte = [IO.File]::ReadAllText($tests, [Text.Encoding]::UTF8)
        $lu = [regex]::Match($texte, '(?m)^\s*node-version\s*:\s*["'']?(\d+(\.\d+){0,2})["'']?\s*$')
        if ($lu.Success) {
            [IO.File]::WriteAllText($fichier, $lu.Groups[1].Value + "`n", (New-Object Text.UTF8Encoding $false))
            return 'tests.yml'
        }
    }
    return 'runner'
}

# Les Cargo.toml que git suit, depuis la racine, avec des barres obliques.
function Lister-Manifeste([string]$racine) {
    # Sous Windows PowerShell 5.1, un avertissement de git sur sa sortie d'erreur arrêterait le script.
    $ErrorActionPreference = 'Continue'
    $lus = @(git -C $racine -c core.quotepath=false ls-files -- '*Cargo.toml')
    if ($LASTEXITCODE -ne 0) { throw "git ls-files a échoué dans $racine." }
    return @($lus | Where-Object { $_ -and (Split-Path -Leaf $_) -ceq 'Cargo.toml' })
}

# Appelé comme un script : une action. Chargé par « . » (les tests) : seules les fonctions sont définies.
if ($MyInvocation.InvocationName -ne '.') {
    Set-StrictMode -Version Latest
    $ErrorActionPreference = 'Stop'
    if (-not $Depot) { $Depot = Split-Path -Parent $PSScriptRoot }
    switch ($Action) {
        'Lire' { (Lire-Socle $Depot (Lister-Manifeste $Depot))[0].Version }
        'Monter' { Monter-Socle $Depot (Lire-Socle $Depot (Lister-Manifeste $Depot)) $Vers }
        'Node' { Poser-VersionNode $Depot }
        default { throw 'Dis ce qu''il faut faire : -Action Lire, Monter ou Node.' }
    }
}
