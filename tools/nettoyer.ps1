<#
.SYNOPSIS
Libère la place que prennent les compilations d'un dépôt Aria, ou de tous les dépôts Aria d'un dossier : seulement ce
qui se reconstruit.

.DESCRIPTION
Ce qui est supprimé, et seulement cela :
  - les dossiers de compilation de Rust : un dossier « target » que Cargo a marqué d'un CACHEDIR.TAG ;
  - .work\sortie, .work\en-plus et .work\release : l'exe, les fichiers en plus et le zip, que build.ps1 et empaqueter.ps1 refont ;
  - interface\dist et socle\interface\rendu\dist : l'interface compilée, refaite au build.

Ce qui reste : le code, node_modules (refait par npm ci, mais long à retélécharger), les états d'avant gardés dans
.work (protection-avant-*.json, vitrine-avant-*.json), les copies de travail des sessions (.claude\worktrees) et tout
ce que le script ne reconnaît pas. Il ne suit jamais une
jonction ni un lien, et ne sort jamais du dépôt.

Le script montre ce qu'il supprimerait et la place gagnée, puis demande ton accord. Rien ne part sans lui.

    .\tools\nettoyer.ps1                                ce dépôt
    .\tools\nettoyer.ps1 -Montrer                       essai à blanc : la liste et la place, sans rien supprimer
    .\tools\nettoyer.ps1 -Dossier $env:USERPROFILE\Desktop   tous les dépôts Aria-* de ce dossier

La prochaine compilation sera plus longue : Cargo refait tout ce qu'il avait gardé.
#>
[CmdletBinding()]
param(
    # Un dossier qui contient des dépôts Aria-* (le Bureau) : chacun est nettoyé. Sans lui, le dépôt de ce script.
    [ValidateScript({ Test-Path -LiteralPath $_ -PathType Container })]
    [string]$Dossier,
    # Essai à blanc : la liste et la place gagnée, sans rien supprimer ni demander.
    [switch]$Montrer,
    # Supprime sans demander (pour les tests et les tâches planifiées).
    [switch]$SansDemander
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# Les dossiers refaits par le build, relatifs à la racine d'un dépôt.
$refaits = @('.work\sortie', '.work\en-plus', '.work\release', 'interface\dist', 'socle\interface\rendu\dist')

# Un dossier qui est une jonction ou un lien : jamais suivi, jamais supprimé.
function Est-Lien([IO.FileSystemInfo]$element) {
    return [bool]($element.Attributes -band [IO.FileAttributes]::ReparsePoint)
}

# La taille d'un dossier, sans suivre les jonctions qu'il contiendrait.
function Mesurer-Dossier([string]$chemin) {
    $total = [long]0
    $aVoir = New-Object Collections.Generic.Stack[string]
    $aVoir.Push($chemin)
    while ($aVoir.Count -gt 0) {
        $courant = $aVoir.Pop()
        foreach ($element in @(Get-ChildItem -LiteralPath $courant -Force -ErrorAction SilentlyContinue)) {
            if (Est-Lien $element) { continue }
            if ($element.PSIsContainer) { $aVoir.Push($element.FullName) }
            else { $total += $element.Length }
        }
    }
    return $total
}

# Les dossiers de compilation de Rust d'un dépôt : « target » avec un CACHEDIR.TAG, jusqu'à quatre niveaux, sans
# entrer dans node_modules, .git, .claude (les copies de travail des sessions, peut-être en pleine compilation), ni
# dans un target déjà trouvé.
function Trouver-Target([string]$racine) {
    $trouves = New-Object Collections.Generic.List[string]
    $aVoir = New-Object Collections.Generic.Queue[object]
    $aVoir.Enqueue(@($racine, 0))
    while ($aVoir.Count -gt 0) {
        $courant, $profondeur = $aVoir.Dequeue()
        foreach ($element in @(Get-ChildItem -LiteralPath $courant -Directory -Force -ErrorAction SilentlyContinue)) {
            if ((Est-Lien $element) -or $element.Name -in 'node_modules', '.git', '.claude') { continue }
            if ($element.Name -eq 'target' -and (Test-Path -LiteralPath (Join-Path $element.FullName 'CACHEDIR.TAG') -PathType Leaf)) {
                $trouves.Add($element.FullName)
            }
            elseif ($profondeur -lt 4) {
                $aVoir.Enqueue(@($element.FullName, ($profondeur + 1)))
            }
        }
    }
    return , $trouves.ToArray()
}

# Ce qui se supprimerait dans un dépôt : chemin et taille.
function Lister-ASupprimer([string]$racine) {
    $candidats = New-Object Collections.Generic.List[string]
    foreach ($t in (Trouver-Target $racine)) { $candidats.Add($t) }
    foreach ($relatif in $refaits) {
        $chemin = Join-Path $racine $relatif
        if (Test-Path -LiteralPath $chemin -PathType Container) { $candidats.Add($chemin) }
    }
    $racinePleine = [IO.Path]::GetFullPath($racine).TrimEnd('\') + '\'
    foreach ($chemin in $candidats) {
        $element = Get-Item -LiteralPath $chemin -Force
        # Ni jonction, ni chemin qui sortirait du dépôt.
        if ((Est-Lien $element) -or -not [IO.Path]::GetFullPath($chemin).StartsWith($racinePleine, [StringComparison]::OrdinalIgnoreCase)) {
            continue
        }
        [pscustomobject]@{ Depot = Split-Path -Leaf $racine; Chemin = $chemin; Octets = (Mesurer-Dossier $chemin) }
    }
}

function Lisible([long]$octets) {
    if ($octets -ge 1GB) { return '{0:N1} Go' -f ($octets / 1GB) }
    if ($octets -ge 1MB) { return '{0:N0} Mo' -f ($octets / 1MB) }
    return '{0:N0} Ko' -f ($octets / 1KB)
}

# Les dépôts visés : celui du script, ou les Aria-* d'un dossier (un dépôt git chacun).
$depots = @()
if ($Dossier) {
    $depots = @(Get-ChildItem -LiteralPath $Dossier -Directory -Filter 'Aria-*' -Force |
            Where-Object { -not (Est-Lien $_) -and (Test-Path -LiteralPath (Join-Path $_.FullName '.git')) } |
            ForEach-Object { $_.FullName })
}
else {
    $depots = @(Split-Path -Parent $PSScriptRoot)
}

$liste = @($depots | ForEach-Object { Lister-ASupprimer $_ })
if ($liste.Count -eq 0) {
    Write-Host 'Rien à nettoyer.' -ForegroundColor Cyan
    exit 0
}
$total = [long]0
foreach ($ligne in $liste) {
    $total += $ligne.Octets
    Write-Host ("  {0,10}  {1}" -f (Lisible $ligne.Octets), $ligne.Chemin)
}
Write-Host ''
Write-Host "Place gagnée : $(Lisible $total), dans $(@($liste | Select-Object -ExpandProperty Depot -Unique).Count) dépôt(s)."

if ($Montrer) {
    Write-Host 'Essai à blanc : rien n''a été supprimé.' -ForegroundColor Cyan
    exit 0
}
if (-not $SansDemander) {
    $reponse = (Read-Host 'Supprimer ces dossiers ? Ils se refont à la prochaine compilation. (o/N)').Trim()
    if ($reponse -notmatch '^[oO]') {
        Write-Host 'Rien n''a été supprimé.'
        exit 0
    }
}

$echecs = 0
foreach ($ligne in $liste) {
    try {
        Remove-Item -LiteralPath $ligne.Chemin -Recurse -Force
        Write-Host "  supprimé : $($ligne.Chemin)"
    }
    catch {
        # Un fichier verrouillé (une compilation en cours, l'exe lancé) : le reste continue.
        $echecs++
        Write-Warning "Pas supprimé : $($ligne.Chemin) ($($_.Exception.Message))"
    }
}
if ($echecs -gt 0) {
    Write-Warning "$echecs dossier(s) pas supprimé(s) : ferme ce qui s'en sert (compilation, exe lancé), puis relance."
    exit 1
}
Write-Host "Fait : $(Lisible $total) libérés." -ForegroundColor Cyan
