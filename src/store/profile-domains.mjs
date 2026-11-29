// The cloud v1 profile schema is shared with offline backups. Local account IDs are scoped to one installation.
export const profileDomains = [
    ['artifacts', 'artifacts'], ['presets', 'presets'], ['kumi', 'kumi'], ['miyoushe', 'miyoushe'],
    ['comparisonSettings', 'comparison_settings'], ['teamDpsConfigurations', 'team_dps_configurations'],
    ['teamDpsTasks', 'team_dps_tasks'],
]

export const backupDomains = [...profileDomains, ['dslLibrary', 'dsl_library']]
