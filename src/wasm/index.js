import {useMona} from "./mona"
import {nativeEnabled, nativeRequest} from "../native/client.mjs"
import {nativeInput} from "../native/input.mjs"
import {nativeArtifactRank} from "../native/artifacts.mjs"

export { team_optimize } from "./team_optimize"
export { wasmSingleOptimize } from "./single_optimize"

async function initWasm() {
    return await import("mona")
}

export async function wasmBonusPerStat(input) {
    if (nativeEnabled()) {
        return nativeRequest({ operation: 'bonus_per_stat', input: nativeInput(input), goal: input.tf })
    }
    const wasm = await initWasm()
    // console.log(input)

    // console.log(ret)
    return wasm.BonusPerStat.bonus_per_stat(input)
}

export async function wasmGetAttribute(input) {
    if (nativeEnabled()) {
        return nativeRequest({ operation: 'attributes', input: nativeInput(input) })
    }
    const wasm = await initWasm()

    return wasm.CommonInterface.get_attribute(input)
}

export async function wasmGetArtifactsRankByCharacter(characterInterface, weaponInterface, tfInterface, artifacts) {
    if (nativeEnabled()) {
        return nativeArtifactRank(characterInterface, weaponInterface, tfInterface, artifacts)
    }
    const mona = await useMona()

    try {
    return mona.CommonInterface.get_artifacts_rank_by_character(
        characterInterface,
        weaponInterface,
        tfInterface,
        artifacts
    )
    } catch (error) {
        if (error?.message === 'unreachable') throw new Error('此目标的静态评分未实现，请使用实际单人配装')
        throw error
    }
}
