<#
.SYNOPSIS
Lance l'exe d'une appli dans un profil jetable, sans toucher à ton vrai profil ni recopier tes clés.

.DESCRIPTION
Fichier du socle commun : le même dans toutes les applis et dans le dépôt modèle.

Détourne USERPROFILE et HOME vers un dossier neuf de `.work\essai-profil\` le temps de l'essai : l'appli y range
ses données, son journal et le cache de WebView2. Rien n'est écrit dans ton vrai dossier `.Aria-<Nom>`.

Un piège que ce script ferme : une appli qui reprend des clés du Gestionnaire d'identification de Windows lit le
coffre de ton compte, pas celui du profil détourné. Nomme dans -Secrets chaque secret de l'appli : le script pose
d'abord de fausses clés, chiffrées comme le fait le socle (DPAPI, avec « Aria-<Nom> » pour entropie), et l'appli les
trouve déjà là. Après l'essai, il lit le journal du profil et échoue si une reprise du coffre y est notée. Une appli
sans secret le dit : -Secrets @().

L'exe est copié seul dans le profil d'essai : sans son `fichiers.txt` à côté, il ne propose pas de s'installer. Il se
ferme par `--quitter` à la fin de l'attente (ou quand tu le fermes, avec -Secondes 0), puis le profil est supprimé,
sauf avec -Garder. Le script refuse de se lancer si l'appli tourne déjà : la demande irait à la vraie.

Ne vaut pas pour une appli élevée (décision 0017), dont les données ne suivent pas le profil.

    .\tools\essai-profil.ps1 -Exe .\.work\sortie\Aria-Nom\Aria-Nom.exe -Secrets civitai, huggingface
    .\tools\essai-profil.ps1 -Exe .\.work\sortie\Aria-Nom\Aria-Nom.exe -Secrets @() -Secondes 40 -Garder

.EXAMPLE
.\tools\essai-profil.ps1 -Exe .\.work\sortie\Aria-Nom\Aria-Nom.exe -Secrets @() -Secondes 0
#>
#Requires -Version 5.1
[CmdletBinding()]
param(
    # L'exe à lancer (celui que fait .\build.ps1).
    [Parameter(Mandatory)][ValidateNotNullOrEmpty()][string]$Exe,
    # Les noms des secrets de l'appli, ceux du coffre du socle ; @() si elle n'en a aucun. Obligatoire : un oubli
    # ferait recopier de vraies clés.
    [Parameter(Mandatory)][AllowEmptyCollection()][ValidatePattern('\A[a-z0-9]([a-z0-9-]{0,62}[a-z0-9])?\z')]
    [string[]]$Secrets,
    # « Aria-Nom », l'identité de l'appli ; déduit du nom de l'exe.
    [ValidatePattern('\AAria-[A-Za-z0-9]+\z')][string]$Nom,
    # Ce que le journal de l'appli écrit quand elle reprend une clé du coffre de Windows.
    [ValidateNotNullOrEmpty()][string]$MarqueReprise = 'reprise du coffre',
    # Le temps laissé à l'appli pour démarrer, avant de la fermer et de lire son journal. 0 : le script attend que tu
    # fermes l'appli toi-même (« Quitter »), pour l'essayer à la main.
    [ValidateRange(0, 3600)][int]$Secondes = 20,
    # Garde le profil d'essai à la fin (il contient le journal et le cache de WebView2) ; sinon il est supprimé.
    [switch]$Garder
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $Exe -PathType Leaf)) { throw "Exe introuvable : $Exe" }
$exeComplet = (Resolve-Path -LiteralPath $Exe).Path
if (-not $Nom) { $Nom = [IO.Path]::GetFileNameWithoutExtension($exeComplet) }
if ($Nom -notmatch '\AAria-[A-Za-z0-9]+\z') { throw "Nom d'appli non reconnu : « $Nom ». Passe -Nom Aria-<Nom>." }
$processusOuverts = @(Get-Process -Name $Nom, ([IO.Path]::GetFileNameWithoutExtension($exeComplet)) -ErrorAction SilentlyContinue)
if ($processusOuverts.Count -gt 0) { throw "$Nom tourne déjà : quitte-la avant l'essai, sinon la demande irait à elle." }

$racine = Split-Path -Parent $PSScriptRoot
$travail = Join-Path (Join-Path $racine '.work') 'essai-profil'
# Seul ce dossier est vidé ; une jonction à sa place mènerait la suppression hors du dépôt.
foreach ($d in (Join-Path $racine '.work'), $travail) {
    if ((Test-Path -LiteralPath $d) -and ((Get-Item -LiteralPath $d -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "$d est un lien ou une jonction : rien n'est lancé. Retire-le, puis relance."
    }
}

Add-Type -AssemblyName System.Security
$profil = Join-Path $travail (Get-Date -Format 'yyyyMMdd-HHmmss')
$donnees = Join-Path $profil ".$Nom"
$dossierSecrets = Join-Path $donnees 'secrets'
New-Item -ItemType Directory -Path $dossierSecrets -Force | Out-Null
# L'exe seul, hors du dossier du zip : pas de proposition d'installation.
$dossierExe = Join-Path $profil 'exe'
New-Item -ItemType Directory -Path $dossierExe -Force | Out-Null
$exeCopie = Join-Path $dossierExe (Split-Path -Leaf $exeComplet)
Copy-Item -LiteralPath $exeComplet -Destination $exeCopie

# De fausses clés, chiffrées comme l'appli : sans elles, l'appli lirait le vrai coffre de Windows.
$entropie = [Text.Encoding]::UTF8.GetBytes($Nom)
foreach ($secret in $Secrets) {
    $clair = [Text.Encoding]::UTF8.GetBytes('cle-factice-pour-l-essai')
    $chiffre = [Security.Cryptography.ProtectedData]::Protect($clair, $entropie, [Security.Cryptography.DataProtectionScope]::CurrentUser)
    [IO.File]::WriteAllBytes((Join-Path $dossierSecrets "$secret.dpapi"), $chiffre)
}

$avantProfil = $env:USERPROFILE
$avantMaison = $env:HOME
$echec = $null
try {
    $env:USERPROFILE = $profil
    $env:HOME = $profil
    Write-Host "Profil d'essai : $profil"
    $processus = Start-Process -FilePath $exeCopie -PassThru
    if ($Secondes -eq 0) {
        Write-Host "L'appli est ouverte : essaie-la, puis ferme-la avec « Quitter »."
        $processus.WaitForExit()
    }
    else {
        Start-Sleep -Seconds $Secondes
    }
    if ($processus.HasExited) {
        if ($Secondes -ne 0) {
            $echec = "L'appli s'est arrêtée seule (code $($processus.ExitCode)) avant la fin de l'attente."
        }
    }
    else {
        # Une seconde instance transmet la demande à la première, qui se ferme comme par « Quitter ».
        & $exeCopie --quitter
        if (-not $processus.WaitForExit(30000)) {
            Write-Warning "L'appli ne s'est pas fermée en 30 s : arrêt forcé."
            Stop-Process -Id $processus.Id -Force
        }
    }
}
finally {
    $env:USERPROFILE = $avantProfil
    $env:HOME = $avantMaison
}

# Le journal dit ce qui s'est passé ; il ne contient jamais de secret.
$journal = Join-Path $donnees 'journal.json'
$lignes = @()
if (Test-Path -LiteralPath $journal -PathType Leaf) {
    # En 5.1, ConvertFrom-Json rend le tableau en un seul objet : on l'affecte, puis on le déroule.
    $lu = [IO.File]::ReadAllText($journal, [Text.Encoding]::UTF8) | ConvertFrom-Json
    $lignes = @($lu)
    Write-Host "Journal du profil d'essai ($($lignes.Count) lignes) :"
    foreach ($ligne in $lignes) { Write-Host ("  {0}  {1}  {2}" -f $ligne.date, $ligne.type, $ligne.bilan) }
}
else {
    Write-Warning "Aucun journal : l'appli ne s'est pas lancée jusqu'au bout."
}

$marque = "*$([Management.Automation.WildcardPattern]::Escape($MarqueReprise))*"
$reprises = @($lignes | Where-Object { "$($_.bilan)" -like $marque -or "$($_.type)" -like $marque })
if ($reprises.Count -gt 0) {
    $echec = "Le journal note « $MarqueReprise » : une vraie clé a été recopiée dans le profil d'essai. Il est gardé : supprime-le."
    $Garder = $true
}

if ($Garder) {
    Write-Host "Profil gardé : $profil"
}
else {
    # Le profil est sous .work\essai-profil\ : on ne supprime que ce qu'on vient de créer.
    if ($profil.StartsWith($travail, [StringComparison]::OrdinalIgnoreCase)) {
        # WebView2 tient encore ses fichiers quelques secondes après la fermeture : on réessaie. Un profil resté
        # là ne doit pas cacher le résultat de l'essai, d'où un avertissement et pas une erreur.
        $essaisRestants = 30
        while (Test-Path -LiteralPath $profil) {
            try {
                Remove-Item -LiteralPath $profil -Recurse -Force
            }
            catch {
                $essaisRestants--
                if ($essaisRestants -le 0) {
                    Write-Warning "Profil d'essai non supprimé ($($_.Exception.Message)). Supprime-le à la main : $profil"
                    break
                }
                Start-Sleep -Seconds 1
            }
        }
        if (-not (Test-Path -LiteralPath $profil)) { Write-Host "Profil d'essai supprimé." }
    }
}
if ($null -ne $echec) { throw $echec }
Write-Host 'Essai terminé : aucune clé reprise du coffre Windows.'
