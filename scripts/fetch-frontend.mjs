// Checks out the frontend of an upstream Vikunja release into .vikunja/.
// Usage: node scripts/fetch-frontend.mjs [tag]   (defaults to the latest release)

import {execFileSync} from 'node:child_process'
import fs from 'node:fs/promises'
import path from 'node:path'
import {fileURLToPath} from 'node:url'

const REPOSITORY = 'go-vikunja/vikunja'

const rootDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const checkoutDir = path.join(rootDir, '.vikunja')

async function latestReleaseTag() {
	const headers = {Accept: 'application/vnd.github+json'}
	if (process.env.GITHUB_TOKEN) {
		headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`
	}
	const response = await fetch(`https://api.github.com/repos/${REPOSITORY}/releases/latest`, {headers})
	if (!response.ok) {
		throw new Error(`Failed to look up the latest Vikunja release: HTTP ${response.status}`)
	}
	const {tag_name: tag} = await response.json()
	return tag
}

const tag = process.argv[2] || await latestReleaseTag()
const git = (...args) => execFileSync('git', args, {cwd: checkoutDir, stdio: ['ignore', 'ignore', 'inherit']})

await fs.rm(checkoutDir, {recursive: true, force: true})
await fs.mkdir(checkoutDir)
git('-c', 'advice.detachedHead=false', 'clone', '--depth', '1', '--branch', tag, '--filter=blob:none', '--sparse', `https://github.com/${REPOSITORY}.git`, '.')
git('sparse-checkout', 'set', 'frontend')

console.log(`tag=${tag}`)
