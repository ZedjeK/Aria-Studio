import { describe, expect, it } from 'vitest';
import type { TourConversation } from './api';
import {
  ECRIRE,
  attentesConversation,
  cleConversation,
  conversationGardee,
  dernierPrompt,
  garderSaisie,
  lireSaisie,
  echanges,
  comprisDernier,
  demandeRetrait,
  pourModifier,
  pourReessayer,
  rangerConversations,
  reponse,
  texteACopier,
  unTourEnArriere,
  type MessageConversation,
} from './conversation';

const tour = (prompt: string | null): TourConversation => ({
  message: 'Compris.',
  fiche: [{ nom: 'Sujet', valeur: 'un renard' }],
  questions: [],
  prompt,
  brut: '{"message":"Compris."}',
  alertes: [],
  modele: 'mistral.gguf',
  dureeS: 1.2,
});

describe('Conversation', () => {
  it('rend les échanges tels que le LLM les attend', () => {
    const messages: MessageConversation[] = [
      { role: 'user', texte: 'un renard' },
      { role: 'assistant', tour: tour(null) },
      { role: 'user', texte: ECRIRE },
    ];
    expect(echanges(messages)).toEqual([
      { role: 'user', content: 'un renard' },
      { role: 'assistant', content: '{"message":"Compris."}' },
      { role: 'user', content: 'ÉCRIS LE PROMPT' },
    ]);
    expect(dernierPrompt(messages)).toBeNull();
    expect(dernierPrompt([...messages, { role: 'assistant', tour: tour('A fox') }])).toBe('A fox');
    expect(reponse('Quel décor ?', 'Forêt')).toBe('Quel décor ? → Forêt');
  });

  it('revient en arrière, réessaie et modifie', () => {
    const messages: MessageConversation[] = [
      { role: 'user', texte: 'un renard' },
      { role: 'assistant', tour: tour(null) },
      { role: 'user', texte: 'dans la neige' },
      { role: 'assistant', tour: tour('A fox') },
    ];
    expect(unTourEnArriere(messages)).toEqual(messages.slice(0, 2));
    expect(unTourEnArriere(messages.slice(0, 3))).toEqual(messages.slice(0, 2));
    expect(unTourEnArriere(messages.slice(0, 2))).toEqual([]);
    expect(unTourEnArriere([])).toEqual([]);

    expect(pourReessayer(messages)).toEqual({ avant: messages.slice(0, 2), texte: 'dans la neige' });
    expect(pourReessayer(messages.slice(0, 3))).toBeNull();
    expect(pourReessayer([])).toBeNull();

    expect(pourModifier(messages, 2)).toEqual({ avant: messages.slice(0, 2), texte: 'dans la neige' });
    expect(pourModifier(messages, 1)).toBeNull();
    expect(pourModifier([{ role: 'user', texte: ECRIRE }], 0)).toBeNull();
  });

  it('montre ce que le LLM a compris et sait le lui faire oublier', () => {
    const messages: MessageConversation[] = [
      { role: 'user', texte: 'un renard' },
      { role: 'assistant', tour: tour(null) },
    ];
    expect(comprisDernier(messages)).toEqual([{ nom: 'Sujet', valeur: 'un renard' }]);
    expect(comprisDernier(messages.slice(0, 1))).toEqual([]);
    expect(demandeRetrait('Sujet', 'un renard')).toBe('Retire ça de ce que tu as compris : Sujet : un renard');
  });

  it('copie le prompt écrit, sinon le message', () => {
    expect(texteACopier({ role: 'user', texte: 'bonjour' })).toBe('bonjour');
    expect(texteACopier({ role: 'assistant', tour: tour('A fox') })).toBe('A fox');
    expect(texteACopier({ role: 'assistant', tour: tour(null) })).toBe('Compris.');
  });

  it('relit une conversation gardée sans lui faire confiance', () => {
    const gardee = [{ role: 'user', texte: 'x' }, { role: 'assistant', tour: tour('A fox') }];
    expect(conversationGardee(gardee)).toHaveLength(2);
    expect(conversationGardee([{ role: 'user', texte: 3 }])).toEqual([]);
    expect(conversationGardee('n’importe quoi')).toEqual([]);
  });

  it('garde une conversation par atelier et par plan', () => {
    expect(cleConversation('image')).toBe('aria-scenario-conversation');
    expect(cleConversation('retouche')).toBe('aria-scenario-conversation-retouche');
    expect(cleConversation('plan', 2)).toBe('aria-scenario-conversation-plan-2');
    // Un tour gardé avant les alertes en reçoit une liste vide.
    const { alertes: _sans, ...ancien } = tour('A fox');
    const relue = conversationGardee([{ role: 'assistant', tour: ancien }]);
    expect(relue[0]).toEqual({ role: 'assistant', tour: tour('A fox') });
  });
});

describe('Conversations des plans', () => {
  const stockage = (debut: Record<string, string>) => {
    const garde = new Map(Object.entries(debut));
    return {
      garde,
      getItem: (c: string) => garde.get(c) ?? null,
      setItem: (c: string, v: string) => void garde.set(c, v),
      removeItem: (c: string) => void garde.delete(c),
    };
  };
  const plan = (k: number) => cleConversation('plan', k);

  it('gardent le message pas encore envoyé, qui suit aussi son plan', () => {
    const s = stockage({});
    garderSaisie(s, plan(1), 'sous la pluie');
    expect(lireSaisie(s, plan(1))).toBe('sous la pluie');
    rangerConversations(s, (r) => (r === 1 ? 0 : r));
    expect(lireSaisie(s, plan(0))).toBe('sous la pluie');
    garderSaisie(s, plan(0), '');
    expect(s.garde.size).toBe(0);
    const refuse = () => {
      throw new Error('stockage indisponible');
    };
    expect(lireSaisie({ getItem: refuse }, plan(0))).toBe('');
    expect(() => garderSaisie({ setItem: refuse, removeItem: refuse }, plan(0), 'x')).not.toThrow();
  });

  it('suivent leur plan quand il change de rang ou disparaît', () => {
    const s = stockage({ [plan(0)]: 'un', [plan(1)]: 'deux', [plan(2)]: 'trois', autre: 'x' });
    rangerConversations(s, (r) => (r === 0 ? 1 : r === 1 ? 0 : r));
    expect([s.getItem(plan(0)), s.getItem(plan(1)), s.getItem(plan(2))]).toEqual(['deux', 'un', 'trois']);
    rangerConversations(s, (r) => (r === 0 ? null : r - 1));
    expect([s.getItem(plan(0)), s.getItem(plan(1)), s.getItem(plan(2))]).toEqual(['un', 'trois', null]);
    expect(s.getItem('autre')).toBe('x');
  });
});

describe('Réponses attendues', () => {
  const plan = (k: number) => cleConversation('plan', k);

  it('se reprennent à la page rouverte, qui apprend leur arrivée', () => {
    const attentes = attentesConversation();
    const attente = attentes.commencer(cleConversation('image'), [{ role: 'user', texte: 'un renard' }]);
    expect(attentes.pour(cleConversation('image'))).toBe(attente);
    expect(attentes.pour(cleConversation('retouche'))).toBeUndefined();
    const vues: (string | null)[] = [];
    const quitter = attentes.ecouter((a) => vues.push(a.cle));
    attentes.finir(attente);
    expect(vues).toEqual([cleConversation('image')]);
    expect(attentes.pour(cleConversation('image'))).toBeUndefined();
    quitter();
    attentes.finir(attentes.commencer(cleConversation('clip'), []));
    expect(vues).toHaveLength(1);
  });

  it('suivent leur plan quand il change de rang, et tombent avec lui', () => {
    const attentes = attentesConversation();
    const premier = attentes.commencer(plan(0), []);
    const second = attentes.commencer(plan(1), []);
    const histoire = attentes.commencer(cleConversation('sequence'), []);
    attentes.renumeroter((r) => (r === 0 ? 1 : r === 1 ? 0 : r));
    expect([premier.cle, second.cle, histoire.cle]).toEqual([plan(1), plan(0), cleConversation('sequence')]);
    attentes.renumeroter((r) => (r === 0 ? null : r - 1));
    expect([premier.cle, second.cle]).toEqual([plan(0), null]);
    attentes.renumeroter((r) => r + 1);
    expect(second.cle).toBeNull();
  });
});
