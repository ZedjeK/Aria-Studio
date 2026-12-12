<#
.SYNOPSIS
Lance l'exe d'Aria Studio dans un profil jetable, sans toucher à ton vrai profil ni recopier tes clés.

.DESCRIPTION
Détourne USERPROFILE et HOME vers un dossier neuf de `.work\essai-profil\` le temps de l'essai : l'appli y range
ses données, son journal et le cache de WebView2. Rien n'est écrit dans ton vrai `.Aria-Studio`.

Un piège que ce script ferme : au premier lancement, l'appli recopie les clés Civitai et Hugging Face que la v2 a
rangées dans le Gestionnaire d'identification de Windows. Ce coffre est celui de ton compte Windows, pas celui du
profil détourné : sans précaution, ta vraie clé serait recopiée dans le profil d'essai. Le script y pose donc d'abord
de fausses clés, chiffrées comme le fait l'appli (DPAPI, avec le nom de l'exe pour entropie) : l'appli les trouve déjà
là et ne lit pas le coffre. Après l'essai, il lit le journal du profil et échoue si une clé y a été reprise du coffre.

L'exe est copié seul dans le profil d'essai : sans son `fichiers.txt` à côté, il ne propose pas de s'installer et ouvre
directement sa fenêtre. L'appli se ferme par `--quitter` à la fin de l'attente (ou quand tu la fermes, avec
-Secondes 0), puis le profil est supprimé, sauf avec -Garder.

    .\tools\essai-profil.ps1 -Exe .\.work\sortie\Aria-Studio\Aria-Studio.exe
    .\tools\essai-profil.ps1 -Exe .\.work\sortie\Aria-Studio\Aria-Studio.exe -Secondes 40 -Garder
    .\tools\essai-profil.ps1 -Exe .\.work\sortie\Aria-Studio\Aria-Studio.exe -Secondes 0    pour l'essayer à la main
#>
[CmdletBinding()]
param(
    # L'exe à lancer (celui que fait .\build.ps1).
    [Parameter(Mandatory)][ValidateNotNullOrEmpty()][string]$Exe,
    # Le temps laissé à l'appli pour démarrer, avant de la fermer et de lire son journal. 0 : le script attend que tu
    # fermes l'appli toi-même (« Quitter »), pour l'essayer à la main.
    [ValidateRange(0, 3600)][int]$Secondes = 20,
    # Garde le profil d'essai à la fin (il contient le journal et le cache de WebView2) ; sinon il est supprimé.
    [switch]$Garder
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# Le dossier de données et le nom des secrets, tels que l'appli les écrit.
$dossierDonnees = '.Aria-Studio'
$nomExeSecret = 'Aria-Studio'
$secrets = @('civitai', 'huggingface')
$repriseDuCoffre = 'Clé reprise du coffre Windows'

if (-not (Test-Path -LiteralPath $Exe -PathType Leaf)) { throw "Exe introuvable : $Exe" }
$exeComplet = (Resolve-Path -LiteralPath $Exe).Path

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
$donnees = Join-Path $profil $dossierDonnees
$dossierSecrets = Join-Path $donnees 'secrets'
New-Item -ItemType Directory -Path $dossierSecrets -Force | Out-Null
# L'exe seul, hors du dossier du zip : pas de proposition d'installation.
$dossierExe = Join-Path $profil 'exe'
New-Item -ItemType Directory -Path $dossierExe -Force | Out-Null
$exeCopie = Join-Path $dossierExe (Split-Path -Leaf $exeComplet)
Copy-Item -LiteralPath $exeComplet -Destination $exeCopie

# De fausses clés, chiffrées comme l'appli : sans elles, l'appli lirait le vrai coffre de Windows.
$entropie = [Text.Encoding]::UTF8.GetBytes($nomExeSecret)
foreach ($nom in $secrets) {
    $clair = [Text.Encoding]::UTF8.GetBytes('cle-factice-pour-l-essai')
    $chiffre = [Security.Cryptography.ProtectedData]::Protect($clair, $entropie, [Security.Cryptography.DataProtectionScope]::CurrentUser)
    [IO.File]::WriteAllBytes((Join-Path $dossierSecrets "$nom.dpapi"), $chiffre)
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

$reprises = @($lignes | Where-Object { "$($_.bilan)" -like "*$repriseDuCoffre*" -or "$($_.type)" -like "*$repriseDuCoffre*" })
if ($reprises.Count -gt 0) {
    $echec = "Le journal note « $repriseDuCoffre » : une vraie clé a été recopiée dans le profil d'essai. Il est gardé : supprime-le."
    $Garder = $true
}

if ($Garder) {
    Write-Host "Profil gardé : $profil"
}
else {
    # Le profil est sous .work\essai-profil\ : on ne supprime que ce qu'on vient de créer.
    if ($profil.StartsWith($travail, [StringComparison]::OrdinalIgnoreCase)) {
        # WebView2 garde ses fichiers ouverts quelques secondes après la fermeture de l'appli : on réessaie.
        $supprime = $false
        foreach ($essai in 1..30) {
            try {
                Remove-Item -LiteralPath $profil -Recurse -Force
                $supprime = $true
                break
            }
            catch {
                Write-Verbose "Essai $essai : $($_.Exception.Message)"
                Start-Sleep -Seconds 1
            }
        }
        if ($supprime) { Write-Host "Profil d'essai supprimé." }
        else { Write-Warning "Profil d'essai encore verrouillé, supprime-le à la main : $profil" }
    }
}
if ($null -ne $echec) { throw $echec }
Write-Host 'Essai terminé : aucune clé reprise du coffre Windows.'
