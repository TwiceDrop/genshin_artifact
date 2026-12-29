import { readFileSync } from 'node:fs'
import { compileScript, parse } from '@vue/compiler-sfc'
import ts from 'typescript'

const read = filename => readFileSync(new URL('../../src/pages/NewArtifactPlanPage/' + filename, import.meta.url), 'utf8')

function load(source, imports) {
    const { outputText } = ts.transpileModule(source, { compilerOptions: {
        module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2020,
    } })
    const exports = {}
    new Function('require', 'exports', outputText)(key => imports[key], exports)
    return exports
}

export function loadSimpleCalculator(imports) {
    return load(read('useSimpleCalculation.js'), imports).useSimpleCalculation
}

export function loadSimpleComponent(filename, imports) {
    const { descriptor } = parse(read(filename), { filename })
    const { content } = compileScript(descriptor, { id: 'simple', inlineTemplate: true })
    return load(content, imports).default
}
