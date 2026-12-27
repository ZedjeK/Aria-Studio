<#
.SYNOPSIS
Ce que le kit d'essai au bac (tools\essai-bac.ps1) doit savoir d'Aria Studio.

.DESCRIPTION
Chargé par essai-bac-passage.ps1 après les gestes communs. Le parcours propre à l'appli s'y ajouterait dans une
fonction Scenario-Appli.
#>

[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseDeclaredVarsMoreThanAssignments', '',
    Justification = 'Lue par essai-bac-passage.ps1, qui charge ce fichier.')]
param()

# L'assistant de Studio se ferme par « Plus tard », pas par « Passer ».
$boutonAssistant = '^Plus tard$'
# Il revient à chaque ouverture tant qu'il manque de quoi générer : le kit le referme.
$assistantRevient = $true
