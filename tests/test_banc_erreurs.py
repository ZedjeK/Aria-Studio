"""Casting : ce que dit un banc qui s'arrête sur une erreur (app/casting.py, executer ; app/main.py, /api/bancs).

Un refus du Casting (`ErreurBanc`) est une phrase écrite pour l'utilisateur : elle est dite telle quelle. Toute autre
exception est interne : son texte (chemin, adresse, contenu d'un fichier) n'est pas écrit pour l'utilisateur et ne part
pas dans `etat_public`, que la page lit et que l'API renvoie ; il reste dans le journal. Rien n'est lancé : les
moteurs sont factices et aucun dossier de données n'est écrit.
"""

import asyncio
import unittest
from unittest import mock

from app import casting

SECRET = r"C:\Users\quelqu-un\.Aria-Studio\cle-interne : introuvable"


class Echoue:
    """Un `orchestrateur.comfyui()` qui plante à l'ouverture, comme un moteur qui ne démarre pas."""

    def __init__(self, erreur: Exception):
        self.erreur = erreur

    async def __aenter__(self):
        raise self.erreur

    async def __aexit__(self, *args):
        return False


class FauxOrchestrateur:
    def __init__(self, erreur: Exception):
        self.erreur = erreur

    def comfyui(self):
        return Echoue(self.erreur)

    async def liberer(self):
        pass


class FauxTelechargeur:
    def suspendre(self):
        pass

    def reprendre(self):
        pass


async def _faux_comfy_repond(orchestrateur):
    return False


def _banc(classe):
    """Un banc réduit à ce que lit `executer`, sans passer par le constructeur (catalogue, prompts, dossiers)."""
    banc = classe.__new__(classe)
    banc.id, banc.tache, banc.etat, banc.erreur = "essai", "texte_vers_image", "attente", None
    banc.fait = banc.total = 0
    banc.courant = ""
    banc.resultats = {}
    banc.workflows = []
    banc.candidats = []
    return banc


class UnBancQuiS_Arrete(unittest.TestCase):
    def executer(self, classe, erreur: Exception) -> dict:
        banc = _banc(classe)
        with mock.patch.object(casting, "_garde_vram", return_value=0), \
                mock.patch.object(casting, "comfy_repond", _faux_comfy_repond), \
                mock.patch.object(classe, "_sauver"):
            asyncio.run(banc.executer(FauxOrchestrateur(erreur), FauxTelechargeur()))
        self.assertEqual(banc.etat, "erreur")
        return banc.etat_public()

    def test_une_exception_interne_ne_part_pas_dans_l_etat_public(self):
        for classe in (casting.Banc, casting.BancLLM):
            with self.subTest(classe.__name__):
                with self.assertLogs("app.casting", level="ERROR"):  # le détail va au journal, pas à l'écran des tests
                    etat = self.executer(classe, OSError(SECRET))
                self.assertTrue(etat["erreur"])
                self.assertNotIn("cle-interne", etat["erreur"])
                self.assertNotIn("quelqu-un", etat["erreur"])

    def test_le_detail_reste_dans_le_journal(self):
        banc = _banc(casting.Banc)
        with mock.patch.object(casting, "_garde_vram", return_value=0), \
                mock.patch.object(casting, "comfy_repond", _faux_comfy_repond), \
                mock.patch.object(casting.Banc, "_sauver"), \
                self.assertLogs("app.casting", level="ERROR") as journal:
            asyncio.run(banc.executer(FauxOrchestrateur(OSError(SECRET)), FauxTelechargeur()))
        self.assertIn("cle-interne", "\n".join(journal.output))

    def test_un_refus_du_casting_est_dit_tel_quel(self):
        banc = _banc(casting.Banc)
        with mock.patch.object(casting, "_garde_vram", side_effect=casting.ErreurBanc("VRAM déjà occupée : 4 Go")), \
                mock.patch.object(casting.Banc, "_sauver"):
            asyncio.run(banc.executer(FauxOrchestrateur(OSError(SECRET)), FauxTelechargeur()))
        self.assertEqual(banc.etat_public()["erreur"], "VRAM déjà occupée : 4 Go")

    def test_un_refus_pendant_un_rendu_est_dit_tel_quel(self):
        """« N'a rien produit », « Aucune image rendue » : levés pendant le rendu, ils restent des phrases pour l'utilisateur."""
        phrase = "krea2_turbo n'a rien produit pour portrait"
        for classe in (casting.Banc, casting.BancLLM):
            with self.subTest(classe.__name__):
                etat = self.executer(classe, casting.ErreurBanc(phrase))
                self.assertEqual(etat["erreur"], phrase)


if __name__ == "__main__":
    unittest.main()
