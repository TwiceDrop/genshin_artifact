import {topForecast} from '../algorithms/artifact-planning.mjs'
import { reviewInventory, previewRemoval } from '../algorithms/artifact-retention.mjs'
import { createCompetitionAnalyzer } from '../algorithms/artifact-competition.mjs'
import { createInventoryMatcher, matchArtifact } from '../algorithms/artifact-match.mjs'

const competition = createCompetitionAnalyzer()
const inventory = createInventoryMatcher()
self.onmessage = ({ data: { id, request } }) => {
    function progress(done, total) {
        self.postMessage({ type: 'progress', id, progress: { done, total } })
    }
    try {
        const { item, set, profiles } = request
        const result = request.forecast ? topForecast(item,request.profile,request.third)
            : request.preview ? previewRemoval(request,request.preview,progress,competition)
            : request.retention ? reviewInventory(request,progress,competition)
            : request.competition ? competition(request, progress)
            : item ? matchArtifact(item, set, profiles, { progress }) : inventory(request, progress)
        self.postMessage({ type: 'result', id, result })
    } catch (error) {
        self.postMessage({ type: 'error', id, error: { message: error.message, stack: error.stack } })
    }
}
