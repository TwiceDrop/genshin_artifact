// The one place that wraps the three kernels in the adapter layers.
// The browser entry (mona_wasm/pkg/index.js) and the Node entry (beta-tools/runtime.mjs)
// only load the kernels and data, then call composeKernelApi; change wrapping order here only.
import {withLegacyEnemyBridge} from './enemy-interface.mjs';
import {withLegacyEffectBridge} from './legacy-effect-bridge.mjs';
import {createFacade} from './facade.mjs';
import {createBeta2,createVesnaCandidateValidator} from './vesna-facade.mjs';
import {createLimitedWeaponFacade} from './limited-weapon-facade.mjs';
import {createStellarSupportFacade} from './stellar-support-facade.mjs';
import {createStrengthenedFacade} from './strengthened-facade.mjs';
import {createPreview7201Facade} from './preview-7201-facade.mjs';
import {createExpandedWeaponsFacade} from './expanded-weapons.mjs';
import {withHybridTeamOptimization} from './hybrid-team-optimizer.mjs';
import {withLumineTraveler} from './lumine-traveler-facade.mjs';
import {withLunarDamageContexts} from './lunar-context-facade.mjs';
import {withDirectReactionScope} from './direct-reaction-scope.mjs';
import {withInterfaceContracts} from './interface-contracts.mjs';
import {withDamagePanelRangeOptimization} from './damage-panel-range-optimizer.mjs';
import {applyDataOverlay} from './data-overlay.mjs';
import {withDslSegmentTargets} from './dsl-segment-facade.mjs';
import {withSeasonalArtifacts} from './seasonal-artifacts.mjs';
import weapons from '../src/assets/_gen_weapon.js';

export function originalApiFromBindings(bindings) {
    return {BonusPerStat:bindings.bd,CalcArtifactBestSet:bindings.uC,CalculatorInterface:bindings.K2,
        CommonInterface:bindings.Ps,DSLInterface:bindings.ZB,OptimizeSingleWasm:bindings.E2,PotentialInterface:bindings.gF,
        TeamOptimizationWasm:bindings.B8,TransformativeDamage:bindings.PX};
}

// core: exports of the effect-bridge kernel instance; extension: the initialised extension kernel module.
// overlay: optional content-patch data that replaces entries of `data` (see data-overlay.mjs); every entry
// reaches the data through this function, so the overlay is applied here and nowhere else.
export function composeKernelApi({rawOriginal, core, extension, SegmentExpression, validateDslSyntax, data: packaged, overlay}) {
    const data = applyDataOverlay(packaged, overlay);
    const original = withLegacyEffectBridge(withLegacyEnemyBridge(rawOriginal, core), core);
    const base = createFacade(original, extension, data.vodyanitsa, data.support, data.characters);
    const validateCandidates = createVesnaCandidateValidator(data.support);
    const stellar = createStellarSupportFacade(createLimitedWeaponFacade(createBeta2(base, extension, data.support, validateCandidates), original, data.weapons, data.signatureWeapons), original);
    const strengthened = createStrengthenedFacade(stellar.facade, stellar.transformStellarTarget);
    const api = withInterfaceContracts(withSeasonalArtifacts(withDirectReactionScope(withLunarDamageContexts(withLumineTraveler(withHybridTeamOptimization(
        createExpandedWeaponsFacade(createPreview7201Facade(strengthened, extension), original, extension)))))));
    const panelApi = withDamagePanelRangeOptimization(api, validateCandidates);
    return {api: SegmentExpression ? withDslSegmentTargets(panelApi, SegmentExpression, validateDslSyntax, {
        characters: data.characters, weapons, skillNames: data.skillNames,
    }) : panelApi, original};
}
