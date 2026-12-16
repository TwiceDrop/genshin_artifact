// Radiance changes the reaction of an available hit, not its availability.
export function isAnastasyaHitAvailable(index, { protection, burst_active }, constellation) {
    if (index === 32) return constellation >= 6 && protection === 1
    if (index === 33) return constellation >= 6 && protection === 2
    if (index === 12 || index === 13) return protection === 1
    if ((index >= 14 && index <= 23) || (index >= 27 && index <= 31)) return protection === 2
    if (index === 25) return protection !== 2 && burst_active
    if (index <= 6 || index === 24 || index === 26) return protection !== 2
    return true
}
