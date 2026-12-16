import axios from "axios"
import { client } from "./client"

let computeResultCache = null
let lastComputeResultTime = null
export async function getComputeResultAnalysis() {
    const refresh = async () => {
        const response = await client.get("/compute_result/analysis")
        if (response.status !== 200) {
            throw new Error(response.statusText)
        }
        const data = response.data
        if (!data || !data.success) {
            throw new Error(data.msg ?? "")
        }

        computeResultCache = data.data
        lastComputeResultTime = new Date()
        return data.data
    }

    if (!computeResultCache) {
        return await refresh()
    } else {
        const now = new Date()
        if (now - lastComputeResultTime >= 60 * 60 * 1000) {
            return await refresh()
        } else {
            return computeResultCache
        }
    }
}
