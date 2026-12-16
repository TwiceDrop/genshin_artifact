import { buffs, chars, createTeamContextSource, fixture, gear, sets, TEAM_BUFF_SOURCES, vesna, vody, weapon, weapons } from './reference.mjs'

const defaults = {
    Vodyanitsa: { eActive: true, songActive: true, a1Active: true, a4Active: true,
        c1Active: true, c2Active: true, signatureStacks: 2, signatureBoosted: true },
    Vesna: { vesnaTalentActive: true, vesnaRadiance: true, vesnaTalentCoverage: 0.375 },
    Odette: { odetteRadianceMode: 2, odetteStacks: 4, odetteBlessing: true, odetteSplendor: true,
        odetteDouble: true, odetteDream: true },
    Qiqi: { qiqiTalisman: true, qiqiC6: true },
    Sandrone: { sandroneBlessing: true, sandroneC1: true },
}

function party(label, names = [], wearer = 'Kaeya') {
    const recipient = fixture(wearer)
    recipient.equipped_artifact_ids = []
    recipient.artifacts = []
    const presets = {}, selected = [], inventory = new Map()
    for (const [i, name] of names.entries()) {
        const { character, weapon } = fixture(name)
        character.constellation = 6
        if (name === 'Valeriy') Object.assign(character.params.Valeriy, { directive: true, c2_active: true, c6_active: true })
        const artifactIds = gear.map(piece => {
            const id = piece.id + i * 10
            inventory.set(id, { ...structuredClone(piece), id })
            return id
        })
        const key = 'donor' + i
        const item = { character, weapon, artifactIds, buffs: [], artifactEffectMode: 'auto' }
        presets[key] = { item }
        const source = createTeamContextSource(key, item)
        Object.assign(source.triggers, defaults[name])
        selected.push(source)
    }
    const options = { artifactConfig: { config_archaic_petra: { element: 'Hydro', rate: 0.25 },
        config_blizzard_strayer: { critical_bonus: 0.1 } }, artifactEffectMode: 'auto' }
    return { label, recipient, selected, presets, inventory, options }
}

function* options() {
    for (const wearer of Object.keys(chars)) {
        yield party('solo ' + wearer, [], wearer)
        const sample = party('owners ' + wearer, [], wearer)
        sample.recipient.buffs = ['Furina', 'Linnea', 'Columbina', 'Amber', 'Yaoyao', 'Qiqi', 'Lisa', 'Furina', wearer]
            .map(source_character => ({ name: 'ATKPercentage', source_character }))
        yield sample
    }
    for (const name of Object.keys(buffs)) {
        const sample = party('catalog ' + name)
        sample.recipient.buffs = [{ name: 'ExtensionEffect', source_buff: name }]
        yield sample
    }
}

function* sources() {
    for (const name of TEAM_BUFF_SOURCES) {
        for (const constellation of [0, 1, 2, 4, 6]) for (const front of [false, true]) {
            const row = party('gates ' + name + ' C' + constellation + ' front=' + front, [name])
            row.presets.donor0.item.character.constellation = constellation
            row.selected[0].triggers.recipientOnField = front
            row.consume = true
            yield row
        }
        for (const level of [20, 60]) for (const ascend of [false, true]) {
            const row = party('level ' + name + ' ' + level + (ascend ? '+' : ''), [name])
            Object.assign(row.presets.donor0.item.character, { level, ascend })
            yield row
        }
        const custom = party('custom ' + name, [name])
        custom.options.artifactEffectMode = 'custom'
        const donor = custom.presets.donor0.item
        donor.artifactEffectMode = 'custom'
        donor.artifactConfig = { config_gilded_dreams: { same_count: 1, diff_count: 2, rate: 1 } }
        for (const a of custom.inventory.values()) a.set_name = 'GildedDreams'
        donor.buffs = [
            { name: 'ATKFixed', config: { ATKFixed: { value: 115 } } },
            { name: 'HPFixed', config: { HPFixed: { value: 690 } } },
            { name: 'ElementalMastery', config: { ElementalMastery: { value: 78 } } },
            { name: 'Unknown', lock: true },
        ]
        yield custom
        for (const [id, metadata] of Object.entries(weapons)) {
            if (metadata.type !== chars[name].weapon) continue
            const row = party('weapon ' + name + '/' + id, [name])
            row.presets.donor0.item.weapon = weapon(id)
            yield row
        }
        for (const { name2 } of Object.values(sets)) {
            const row = party('set ' + name + '/' + name2, [name])
            for (const piece of row.inventory.values()) piece.set_name = name2
            yield row
        }
    }
}

function* interactions() {
    for (const front of [true, false]) {
        const row = party('conduct front=' + front, ['Qiqi'], 'Mitya')
        Object.assign(row.recipient.character.params.Mitya, { core_mode: 1, on_field: front })
        row.selected[0].triggers.recipientOnField = front
        row.consume = true
        yield row
    }
    const ordinary = party('party ordinary', ['Vodyanitsa', 'Qiqi', 'Vesna'], 'Sandrone')
    ordinary.recipient.team_effects = { stellar_mode: 'ordinary' }
    ordinary.recipient.target_function = fixture('Sandrone', 'SandroneStellarSwirl').target_function
    ordinary.presets.donor0.item.weapon = weapon('HymnOfTheMaelstrom')
    ordinary.presets.donor0.item.character.params.Vodyanitsa.c4_stacks = 2
    ordinary.presets.donor2.item.weapon = weapon('BeyondTheChrysalis')
    ordinary.consume = true
    yield ordinary
    for (const mode of ['stellar', undefined]) {
        const row = structuredClone(ordinary)
        row.label = 'party ' + (mode ?? 'target inference')
        row.recipient.team_effects = { stellar_mode: mode }
        yield row
    }
    const inferred = party('inferred Vesna', ['Vodyanitsa'], 'Vesna')
    inferred.recipient.character.params.Vesna.radiance = true
    yield inferred

    for (const refine of [1, 2, 3, 4, 5]) for (const front of [true, false]) {
        const row = party('party weapons R' + refine + ' front=' + front, ['Odette', 'Mitya', 'Valeriy'])
        const sword = weapon('AthameArtis')
        const catalyst = weapon('AngelosHeptades')
        sword.refine = catalyst.refine = refine
        sword.params.AthameArtis = { rate: 0.625, magus: true }
        catalyst.params.AngelosHeptades.shield_rate = 0.375
        row.presets.donor0.item.weapon = sword
        row.presets.donor1.item.weapon = catalyst
        for (const entry of row.selected) entry.triggers.recipientOnField = front
        row.consume = true
        yield row
    }

    const linked = party('manual same donor', ['Vodyanitsa', 'Qiqi', 'Vesna'])
    linked.recipient.buffs = [
        { name: 'QiqiTalent2StellarConduct', source_effect: 'preset:donor1:QiqiTalent2StellarConduct', config: 'NoConfig' },
        { name: 'VodyanitsaC1', source_id: 'preset:donor0', config: { VodyanitsaC1: { hp: 90000 } } },
        { name: 'VodyanitsaA4', source_id: 'different', config: 'NoConfig' },
        { name: 'VesnaTalent1', config: { VesnaTalent1: { atk: 3000, coverage: 0.1 } } },
        { name: 'CustomBonus', source_id: 'preset:donor2', source_character: 'Furina' },
    ]
    yield linked
    const moved = structuredClone(linked)
    moved.label = 'manual changed gear'
    moved.presets.donor0.item.artifactIds = [-1, -1, 3, -1, null]
    yield moved

    for (const owner of ['Vodyanitsa', 'Vesna', 'Odette', 'Qiqi', 'Sandrone']) {
        const inactive = party('inactive ' + owner, [owner])
        inactive.selected[0].triggers = {}
        yield inactive
    }
    const locked = party('signature inactive', ['Vodyanitsa'])
    locked.presets.donor0.item.weapon = weapon('HymnOfTheMaelstrom')
    locked.selected[0].triggers.signatureOnField = false
    yield locked
    const mismatch = party('nightweaver both', ['Mitya'])
    mismatch.presets.donor0.item.weapon = weapon('NightweaversLookingGlass')
    Object.assign(mismatch.presets.donor0.item.weapon.params.NightweaversLookingGlass,
        { northernmost_runo_active: true, crescent_verse_active: true })
    yield mismatch
}

function* savedInputs() {
    // Assemble the page's complete config from the released metadata, including
    // inactive fields that a partial input would never send to the kernel.
    const full = {}
    for (const { name2, config2, config4 } of Object.values(sets)) {
        const params = [...(config2 ?? []), ...(config4 ?? [])]
        if (params.length) {
            const key = 'config' + name2.replace(/[A-Z]/g, letter => '_' + letter.toLowerCase())
            full[key] = Object.fromEntries(params.map(p => [p.name, structuredClone(p.default)]))
        }
    }
    for (const mode of ['auto', 'custom']) {
        const row = party('saved full sets ' + mode, ['Odette', 'Mitya'])
        row.options = { artifactConfig: structuredClone(full), artifactEffectMode: mode }
        for (const { item } of Object.values(row.presets)) {
            item.artifactEffectMode = 'custom'
            item.artifactConfig = structuredClone(full)
        }
        row.consume = true
        yield row
    }
    // Older weapon switches and partial params are still read by the 7.3
    // runtime. These examples come from its own synthetic inputs.
    for (const sample of [vody, vesna]) {
        const name = sample.character.name
        const row = party('saved ' + name, [name])
        row.presets.donor0.item.character = structuredClone(sample.character)
        row.presets.donor0.item.weapon = structuredClone(sample.weapon)
        yield row
    }
    for (const [name, settings] of [
        ['Mitya', { core_mode: 1 }],
        ['Valeriy', { directive: true }],
        ['Vesna', { radiance: true }],
    ]) {
        const row = party('saved partial ' + name, [name])
        row.presets.donor0.item.character.params = { [name]: settings }
        yield row
    }
    for (const name of ['Vesna', 'Mitya', 'Valeriy']) {
        const row = party('saved NoConfig ' + name, [name])
        row.presets.donor0.item.character.params = 'NoConfig'
        yield row
    }
    for (const [name, id, settings] of [
        ['Vesna', 'AthameArtis', { burst_hit: true, secret_rite: true, rate: 0.5 }],
        ['Vesna', 'AthameArtis', { burst_hit: false, secret_rite: true, rate: 1 }],
        ['Vesna', 'AthameArtis', { burst_hit: true, secret_rite: true, rate: 0 }],
        ['Mitya', 'AngelosHeptades', { shield_active: true, rate: 0.25 }],
        ['Mitya', 'AngelosHeptades', { shield_active: true, rate: 0 }],
        ['Mitya', 'AngelosHeptades', { shield_active: false, rate: 1 }],
        ['Mitya', 'NightweaversLookingGlass', { skill_active: true, lunar_bloom_active: false, skill_rate: 0.375 }],
    ]) {
        const row = party('saved ' + id + ' ' + settings.rate, [name])
        row.presets.donor0.item.weapon = { ...weapon(id), params: { [id]: settings } }
        yield row
    }
    const keyed = party('saved linked import key', ['Qiqi'])
    const item = keyed.presets.donor0.item
    item.miyousheKey = 'synthetic-healer'
    const entry = createTeamContextSource('donor0', item)
    Object.assign(entry.triggers, defaults.Qiqi)
    keyed.selected = [entry]
    keyed.recipient.buffs = [{ name: 'QiqiTalent2StellarConduct',
        source_effect: entry.sourceId + ':QiqiTalent2StellarConduct', config: 'NoConfig' }]
    yield keyed
}

function* invalid() {
    const errors = {
        'deleted preset': row => { delete row.presets.donor0 },
        'unsupported donor': row => { row.presets.donor0.item.character.name = 'Amber' },
        'no weapon': row => { delete row.presets.donor0.item.weapon },
        'same character': row => { row.presets.donor0.item.character.name = 'Kaeya' },
        'empty identity': row => { row.selected[0].sourceId = '' },
        'duplicate identity': row => { row.selected[1].sourceId = row.selected[0].sourceId },
        'duplicate donor': row => { row.presets.donor1.item.character.name = 'Odette' },
        'unsaved gear': row => { delete row.presets.donor0.item.artifactIds },
        'duplicate id': row => { row.presets.donor0.item.artifactIds = [1, 1] },
        'recipient overlap': row => { row.recipient.equipped_artifact_ids = [null, -1, 2] },
        'donor overlap': row => { row.presets.donor1.item.artifactIds = [1] },
        'missing gear': row => { row.inventory.delete(1) },
        'bad radiance': row => { row.selected[0].triggers.odetteRadianceMode = 3 },
        'bad stacks': row => { row.selected[0].triggers.odetteStacks = 2.5 },
        'freed gear after failure': row => {
            row.selected[0].triggers.odetteStacks = 7
            row.presets.donor1.item.artifactIds = [1]
        },
        'overlap before missing gear': row => { row.presets.donor1.item.artifactIds = [1, 99] },
    }
    for (const [label, change] of Object.entries(errors)) {
        const row = party('invalid ' + label, ['Odette', 'Qiqi'])
        change(row)
        yield row
    }
    yield party('invalid too many', ['Vodyanitsa', 'Qiqi', 'Mitya', 'Sandrone'])
    const badStacks = party('invalid signature stacks', ['Vodyanitsa'])
    badStacks.presets.donor0.item.weapon = weapon('HymnOfTheMaelstrom')
    badStacks.selected[0].triggers.signatureStacks = 4
    yield badStacks
    for (const [label, name, id, settings] of [
        ['song source HP', 'Vodyanitsa', 'HymnOfTheMaelstrom', { hp: 500001 }],
        ['wind coverage', 'Vesna', 'BeyondTheChrysalis', { loyal_rate: -1 }],
        ['sword coverage', 'Vesna', 'AthameArtis', { rate: 2 }],
        ['sword trigger', 'Vesna', 'AthameArtis', { burst_hit: 'yes' }],
        ['sword rite', 'Vesna', 'AthameArtis', { burst_hit: false, secret_rite: 'yes' }],
        ['shield coverage', 'Mitya', 'AngelosHeptades', { shield_rate: 2 }],
        ['lunar trigger', 'Mitya', 'NightweaversLookingGlass', { lunar_bloom_active: 1 }],
        ['lunar coverage', 'Mitya', 'NightweaversLookingGlass', { lunar_rate: 2 }],
        ['lunar partial', 'Mitya', 'NightweaversLookingGlass',
            { skill_active: true, lunar_bloom_active: true, skill_rate: 0.5, lunar_rate: 0.5 }],
        ['lunar overlap', 'Mitya', 'NightweaversLookingGlass', { skill_active: false, overlap_rate: 0.5 }],
    ]) {
        const row = party('invalid ' + label, [name])
        row.presets.donor0.item.weapon = { ...weapon(id), params: { [id]: settings } }
        yield row
    }
}

export function* cases() {
    yield* options()
    yield* sources()
    yield* interactions()
    yield* savedInputs()
    yield* invalid()
}
