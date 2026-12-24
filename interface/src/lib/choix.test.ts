import { describe, expect, it } from 'vitest';
import { garderChoix } from './choix';

describe('Choix relus', () => {
  const proposes = { modele: ['a', 'b'], format: ['1:1', '16:9'], llm: ['x', 'y'] };
  const defauts = { modele: 'a', format: '1:1', llm: 'x' };

  it('restent ceux de l’utilisateur tant qu’ils sont proposés', () => {
    expect(garderChoix({ modele: 'b', format: '16:9', llm: 'y' }, proposes, defauts)).toEqual({
      modele: 'b',
      format: '16:9',
      llm: 'y',
    });
  });

  it('reviennent au défaut un par un quand ils disparaissent', () => {
    expect(garderChoix({ modele: 'parti', format: '16:9', llm: '' }, proposes, defauts)).toEqual({
      modele: 'a',
      format: '16:9',
      llm: 'x',
    });
  });
});
