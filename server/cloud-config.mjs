export function withDefaultCloudUrl(saved, packagedUrl = '') {
    return saved?.url ? saved : { url: process.env.VUE_APP_MONA_CLOUD_URL || packagedUrl }
}

// These reads never send a session. A public endpoint's 401 says nothing about the signed-in user.
export function isPublicDslPath(path) {
    return /^\/?v1\/dsl-(?:catalog|shares)\/[A-Za-z0-9-]+(?:[?#]|$)/.test(path)
}
