import { Channel, invoke } from '@tauri-apps/api/core'

export type GithubUpdate = {
	version: string
	currentVersion: string
	assetName: string
	assetUrl: string
	size: number
	digest?: string | null
	notes?: string | null
	htmlUrl: string
}

export type GithubUpdateProgress = {
	downloaded: number
	total?: number | null
	percent: number
}

export async function checkGithubUpdate(): Promise<GithubUpdate | null> {
	return await invoke<GithubUpdate | null>('github_check_update')
}

export async function downloadGithubUpdate(
	update: GithubUpdate,
	onProgress: (progress: GithubUpdateProgress) => void,
): Promise<string> {
	return await invoke<string>('github_download_update', {
		assetUrl: update.assetUrl,
		assetName: update.assetName,
		digest: update.digest ?? null,
		onProgress: new Channel<GithubUpdateProgress>(onProgress),
	})
}

export async function installGithubUpdate(installerPath: string): Promise<void> {
	await invoke('github_install_update', { installerPath })
}
