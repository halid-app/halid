// The recipe library (FR-ADJ-06): each variant keeps its own copy of the recipe it uses.
import { useShallow } from 'zustand/react/shallow';
import { runCommand } from '../../commands';
import { lastUsedText, recipeSteps } from '../../domain/recipes';
import { readSteps } from '../../domain/steps';
import { stockName } from '../../domain/stocks';
import { keyLabel } from '../../keys/describe';
import { show } from '../../keys/hints';
import { useApp, variantOnShow } from '../../store/app';
import { preferences, useData } from '../../store/data';
import { useActive, useFrame, useOpen } from '../../store/hooks';
import { Button, ButtonKey, SectionLabel } from '../../ui';
import { StepReadout } from './StepReadout';
import { NamedLibrary } from '../app/NamedLibrary';

const SCOPE = ['dialog.recipes'] as const;

/** The open scan's active frame, while a scan is open: what a recipe can take its steps from. */
function useFrameOnShow() {
  const open = useOpen();
  const screen = useApp((s) => s.screen);
  const frame = useFrame(useActive().id);
  return open && (screen === 'scan' || screen === 'detail') ? frame : undefined;
}

export function RecipeLibrary() {
  const d = useData(
    useShallow((x) => ({
      recipes: x.recipes,
      recipeByStock: x.recipeByStock,
      catalog: x.catalog,
      customStocks: x.customStocks,
      convention: preferences(x).steps,
    })),
  );
  const at = useApp((s) => (s.named?.kind === 'recipes' ? s.named.selected : 0));
  const frame = useFrameOnShow();
  const rows = d.recipes.map((r) => ({
    name: r.name,
    lines: [recipeSteps(r, 'c41', d.convention), lastUsedText(r.name, d, (id) => stockName(id, d))].filter(Boolean),
  }));
  const selected = d.recipes[Math.min(at, d.recipes.length - 1)];
  const open = useOpen();
  const onShow = useApp((s) => !!variantOnShow(s, open));
  const choose = keyLabel('recipes.choose', [...SCOPE]);
  return (
    <NamedLibrary
      kind="recipes"
      title="Recipes"
      sub="Standing Lab steps, carried from roll to roll"
      component="RecipeLibrary"
      rows={rows}
      action={
        frame && (
          <Button size="28" className="flex-none text-small" onClick={() => runCommand('recipes.new')}>
            From frame {frame.index}’s steps <ButtonKey>{keyLabel('recipes.new', [...SCOPE])}</ButtonKey>
          </Button>
        )
      }
      detail={
        selected && (
          <>
            <span className="text-control text-fg-tertiary">Steps</span>
            <StepReadout film="c41" steps={readSteps(d.convention, selected.steps)} className="text-control" />
            {frame && (
              <div className="col-start-2">
                <Button size="26" onClick={() => runCommand('recipes.take')}>
                  Take frame {frame.index}’s steps <ButtonKey>{keyLabel('recipes.take', [...SCOPE])}</ButtonKey>
                </Button>
              </div>
            )}
          </>
        )
      }
      about={
        onShow
          ? `${choose} puts this recipe under every frame of the variant on show, as the roll page’s Recipe choice does: each frame keeps its own steps on top, and still reads step 0. ${choose} again takes the recipe’s new steps. Each variant keeps its own copy: changing or deleting this recipe never changes a roll.`
          : `A recipe sits under every frame’s own steps, so a roll that uses it starts there and still reads step 0. Each variant keeps its own copy: changing or deleting this recipe never changes a roll. Open a roll to use one: in Review, Edit or on its roll page, ${choose} puts it on the variant on show.`
      }
      use={onShow ? [show('recipes.choose', 'use it')] : []}
      deleteLabel="Delete recipe…"
      empty={
        <>
          <SectionLabel>NO RECIPES YET</SectionLabel>
          <span>
            A recipe is a frame’s Lab steps, kept to start the next roll from: in Edit, Save steps as a recipe… in the
            Lab tab or the palette.
          </span>
        </>
      }
    />
  );
}
