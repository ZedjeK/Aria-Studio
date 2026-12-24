import { describe, expect, it } from 'vitest';
import type { EtatMoteur, Pack, PlanAssistant, Telechargement } from './api';
import {
  bilanPlan,
  choixInitial,
  demandesDesPacks,
  echecInstallation,
  etatTelechargement,
  go,
  mentionMoteur,
  moteursAInstaller,
  packsAFinir,
  suiviTelechargements,
} from './assistant';

const GO = 2 ** 30;

function pack(id: string, changements: Partial<Pack> = {}): Pack {
  return {
    id,
    nom: id,
    usage: '',
    conseille: false,
    facultatif: false,
    testee: null,
    taille: 10 * GO,
    aTelecharger: 10 * GO,
    installe: false,
    licences: [],
    licenceAcceptee: null,
    moteursAbsents: [],
    ...changements,
  };
}

const plan = (changements: Partial<PlanAssistant> = {}): PlanAssistant => ({
  fichiers: [],
  aTelecharger: 23 * GO,
  libre: 100 * GO,
  placeOk: true,
  licencesAAccepter: [],
  ...changements,
});

function moteur(nom: string, changements: Partial<EtatMoteur> = {}): EtatMoteur {
  return {
    id: nom.toLowerCase(),
    nom,
    role: '',
    facultatif: false,
    dossier: '',
    version: '1',
    versionInstallee: null,
    statut: 'absent',
    chemin: '',
    externe: false,
    precedente: false,
    aTelecharger: 0,
    occupe: false,
    prerequis: null,
    ...changements,
  };
}

function tache(etat: Telechargement['etat'], recu: number, taille = 100): Telechargement {
  return { id: etat, nom: etat, dossier: 'llm', taille, etat, recu, debit: 0, erreur: null };
}

describe("l'assistant de premier lancement", () => {
  it('coche les packs conseillés pas encore installés', () => {
    const packs = [pack('images', { conseille: true }), pack('video'), pack('llm', { conseille: true, installe: true })];
    expect(choixInitial(packs)).toEqual(['images']);
  });

  it('ne termine qu’avec les packs cochés : un pack déjà installé ne réimpose pas ses favoris', () => {
    const packs = [pack('images', { installe: true }), pack('video')];
    expect(packsAFinir(packs, ['video'])).toEqual(['video']);
    // Rien de coché : le cœur demande au moins un pack, ceux déjà installés.
    expect(packsAFinir(packs, [])).toEqual(['images']);
  });

  it("annonce à l'étape Moteurs ceux qu'un pack coché demande, même facultatifs", () => {
    const packs = [
      pack('images', { nom: 'Images', moteursAbsents: ['ComfyUI'] }),
      pack('llm', { nom: 'Réécriture', moteursAbsents: ['PrismML'] }),
      pack('video', { nom: 'Vidéo', moteursAbsents: ['ComfyUI'] }),
    ];
    const demandes = demandesDesPacks(packs, ['images', 'llm']);
    expect([...demandes]).toEqual([
      ['ComfyUI', ['Images']],
      ['PrismML', ['Réécriture']],
    ]);
    const moteurs = [moteur('ComfyUI'), moteur('PrismML', { facultatif: true }), moteur('Autre', { facultatif: true })];
    expect(moteursAInstaller(moteurs, demandes).map((m) => m.nom)).toEqual(['ComfyUI', 'PrismML']);
    expect(moteurs.map((m) => mentionMoteur(m, demandes))).toEqual(['', ' · pour « Réécriture »', ' · facultatif']);
    // Pack décoché : le moteur facultatif n'est plus demandé. Installé : plus rien à en dire.
    expect(moteursAInstaller(moteurs, demandesDesPacks(packs, ['images'])).map((m) => m.nom)).toEqual(['ComfyUI']);
    expect(moteursAInstaller([moteur('PrismML', { facultatif: true, statut: 'a_jour' })], demandes)).toEqual([]);
  });

  it('dit pourquoi la dernière installation d’un moteur a échoué', () => {
    const tache = { id: 'comfyui', nom: 'ComfyUI', etape: 'Téléchargement', fait: 1, total: 2, erreur: null, fini: false };
    expect(echecInstallation(null)).toBeNull();
    expect(echecInstallation(tache)).toBeNull();
    expect(echecInstallation({ ...tache, fini: true })).toBeNull();
    expect(echecInstallation({ ...tache, fini: true, erreur: 'Espace disque insuffisant' })).toBe(
      'ComfyUI : Espace disque insuffisant',
    );
  });

  it('dit ce que coûte la sélection', () => {
    const packs = [pack('images'), pack('video', { moteursAbsents: ['ComfyUI'] })];
    expect(go(23.4 * GO)).toBe('23 Go');
    expect(bilanPlan(packs, ['images'], plan())).toEqual({
      texte: 'À télécharger : 23 Go (fichiers communs comptés une fois) · 100 Go libres',
      ko: false,
      suivant: true,
      alerte: '',
    });
    const sansPlace = bilanPlan(packs, ['images'], plan({ placeOk: false }));
    expect(sansPlace.ko && !sansPlace.suivant).toBe(true);
    expect(bilanPlan(packs, ['video'], plan()).suivant).toBe(false);
    expect(bilanPlan(packs, [], null)).toMatchObject({ texte: 'Coche au moins un pack.', suivant: false });
    expect(bilanPlan([pack('images', { installe: true })], [], null)).toMatchObject({
      texte: 'Tout est déjà installé.',
      suivant: true,
    });
  });

  it('suit les téléchargements', () => {
    const taches = [tache('termine', 0, GO), tache('en_cours', GO / 2, GO)];
    expect(suiviTelechargements(taches)).toEqual({ texte: '2 Go sur 2 Go', finis: false });
    expect(suiviTelechargements([tache('erreur', 0)]).finis).toBe(true);
    expect(etatTelechargement(tache('en_cours', 25))).toBe('en cours · 25 %');
    expect(etatTelechargement(tache('verification', 0))).toBe('vérification');
  });
});
