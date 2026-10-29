// The recipe library (FR-ADJ-06): the recipes in the order they were made,
// and the selected one's name and steps. A recipe comes from a frame's own
// steps; each variant keeps its own copy of the one it uses.
import type { Recipe } from '../../backend/contract.gen';
import { runCommand } from '../../commands';
import { lastUsedText, recipeSteps } from '../../domain/recipes';
import { readSteps } from '../../domain/steps';
import { stockName } from '../../domain/stocks';
import { keyLabel, keysText } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { preferences, useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { useActive, useFrame, useOpen } from '../../store/hooks';
import { Button, ButtonKey, SectionLabel, SelectionMarker, TextField } from '../atoms';
import { StepReadout } from '../molecules';
import { DialogShell } from './Dialog';

const app = () => useApp.getState();
const SCOPE = ['dialog.recipes'] as const;

/** The open scan's active frame, while a scan is open: what a recipe can take its steps from. */
function useFrameOnShow() {
  const open = useOpen();
  const screen = useApp((s) => s.screen);
  const frame = useFrame(useActive().id);
  return open && (screen === 'scan' || screen === 'detail') ? frame : undefined;
}

function RecipeRow({ r, at, selected }: { r: Recipe; at: number; selected: boolean }) {
  const convention = useData((d) => preferences(d).steps);
  const used = useData((d) => lastUsedText(r.name, d, (id) => stockName(id, d)));
  return (
    <div
      id={`recipe-${at}`}
      role="option"
      aria-selected={selected}
      tabIndex={-1}
      data-component="RecipeRow"
      onClick={() => app().selectRecipe(at)}
      onDoubleClick={() => app().enterRecipe()}
      className={cn(
        'grid cursor-pointer grid-cols-[12px_minmax(0,1fr)] gap-x-2.5 gap-y-1 py-2.5 pr-[18px] pl-2.5 hover:bg-row-hover',
        selected && 'bg-press hover:bg-press',
      )}
    >
      <SelectionMarker on={selected} className="row-span-3 text-[11px]" />
      <span className="truncate text-[13px] font-medium">{r.name}</span>
      <span className="truncate font-mono text-[11.5px] text-fg-secondary">{recipeSteps(r, 'c41', convention)}</span>
      {used && <span className="truncate text-small text-fg-tertiary">{used}</span>}
    </div>
  );
}

function RecipeDetail({ r, armed }: { r: Recipe; armed: boolean }) {
  const convention = useData((d) => preferences(d).steps);
  const frame = useFrameOnShow();
  return (
    <div className="flex flex-col gap-3.5 overflow-auto px-[22px] py-[18px]">
      <div className="grid grid-cols-[110px_minmax(0,1fr)] items-center gap-x-3.5 gap-y-2.5">
        <label htmlFor={IDS.recipeName} className="text-[12.5px] text-fg-tertiary">
          Name
        </label>
        <TextField
          // Its name as the library has it, again after a rename or another choice.
          key={r.name}
          id={IDS.recipeName}
          data-key-scope="recipeName"
          defaultValue={r.name}
          onBlur={(e) => void app().renameRecipe(e.currentTarget.value)}
          className="h-[30px] text-[13px]"
        />
        <span className="text-[12.5px] text-fg-tertiary">Steps</span>
        <StepReadout film="c41" steps={readSteps(convention, r.steps)} className="text-[12.5px]" />
      </div>
      {frame && (
        <div>
          <Button size="sm" onClick={() => runCommand('recipes.take')}>
            Take frame {frame.index}’s steps <ButtonKey>{keyLabel('recipes.take', [...SCOPE])}</ButtonKey>
          </Button>
        </div>
      )}
      <p className="text-[12.5px] leading-[1.55] text-fg-secondary">
        A recipe sits under every frame’s own steps, so a roll that uses it starts there and still reads step 0. Each
        variant keeps its own copy: changing or deleting this recipe never changes a roll. Choose it again on the roll
        page to take the new steps.
      </p>
      <div className="mt-auto flex gap-2">
        <Button variant={armed ? 'confirm' : 'quiet'} size="md" onClick={() => runCommand('recipes.delete')}>
          {armed ? `Delete “${r.name}”` : 'Delete recipe…'}
        </Button>
      </div>
    </div>
  );
}

export function RecipeLibrary() {
  const open = useApp((st) => st.overlay === 'recipes');
  const lib = useApp((st) => st.recipeLib);
  const recipes = useData((d) => d.recipes);
  const frame = useFrameOnShow();
  const at = lib ? Math.min(lib.selected, recipes.length - 1) : 0;
  const selected = recipes[at];
  const close = () => runCommand('dialog.close');
  const hint = [
    `${keysText(['recipes.up', 'recipes.down'], { scopes: [...SCOPE] })} choose`,
    `${keyLabel('recipes.enter', [...SCOPE])} edit name`,
    `${keyLabel('recipes.delete', [...SCOPE])} delete`,
    `${keyLabel('dialog.close')} close`,
  ].join(' · ');
  return (
    <DialogShell
      open={open && !!lib}
      onClose={close}
      title="Recipes"
      focusId={IDS.recipeList}
      component="RecipeLibrary"
      screenLabel="Recipe library"
      className="flex h-[520px] w-[860px] max-w-full flex-col overflow-hidden rounded-dialog border border-line bg-panel"
    >
      <div className="flex h-[52px] flex-none items-center gap-3.5 border-b border-line-subtle px-[22px]">
        <span className="text-[16px] font-semibold">Recipes</span>
        <span className="truncate text-small text-fg-muted">Standing Lab steps, carried from roll to roll</span>
        <div className="flex-1" />
        {frame && (
          <Button size="md" className="flex-none text-small" onClick={() => runCommand('recipes.new')}>
            From frame {frame.index}’s steps <ButtonKey>{keyLabel('recipes.new', [...SCOPE])}</ButtonKey>
          </Button>
        )}
      </div>
      <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)]">
        <div
          id={IDS.recipeList}
          role="listbox"
          aria-label="Recipes"
          aria-activedescendant={selected ? `recipe-${at}` : undefined}
          tabIndex={0}
          className="overflow-auto border-r border-line-subtle py-2 outline-none"
        >
          {recipes.map((r, i) => (
            <RecipeRow key={r.name} r={r} at={i} selected={i === at} />
          ))}
          {!recipes.length && (
            <div className="flex flex-col gap-2 px-[22px] py-3 text-[12.5px] leading-[1.55] text-fg-secondary">
              <SectionLabel>NO RECIPES YET</SectionLabel>
              <span>
                A recipe is a frame’s Lab steps, kept to start the next roll from: in Edit, Save steps as a recipe… in
                the Lab tab or the palette.
              </span>
            </div>
          )}
        </div>
        {selected ? <RecipeDetail r={selected} armed={lib?.armed === selected.name} /> : <div />}
      </div>
      <div className="flex h-[52px] flex-none items-center gap-2 border-t border-line-subtle px-[22px]">
        <span className="truncate font-mono text-[10.5px] text-fg-faint">{hint}</span>
        <div className="flex-1" />
        <Button variant="ghost" size="lg" onClick={close}>
          Close <ButtonKey>{keyLabel('dialog.close')}</ButtonKey>
        </Button>
      </div>
    </DialogShell>
  );
}
