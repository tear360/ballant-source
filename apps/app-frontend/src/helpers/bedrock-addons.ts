import { invoke } from '@tauri-apps/api/core'

export type BedrockAddonHit = {
	project_id: number
	title: string
	slug: string | null
	description: string
	icon_url: string | null
	downloads: number
	author: string | null
	categories: string[]
	date_updated: string | null
	page_url: string | null
}

export type BedrockAddonSearchResults = {
	hits: BedrockAddonHit[]
	total_hits: number
}

export type BedrockInstalledPack = {
	kind: 'resource' | 'behavior'
	dir_name: string
	name: string
}

export type BedrockInstalledAddon = {
	project_id: number
	title: string
	icon_url: string | null
	author: string | null
	file_name: string
	installed_at: number
	packs: BedrockInstalledPack[]
}

export async function bedrockAddonsSearch(
	query: string,
	options?: { sort?: 'popularity' | 'downloads' | 'updated'; offset?: number },
): Promise<BedrockAddonSearchResults> {
	return await invoke<BedrockAddonSearchResults>('plugin:bedrock_addons|bedrock_addons_search', {
		query,
		sort: options?.sort ?? 'popularity',
		offset: options?.offset ?? 0,
	})
}

export async function bedrockAddonsInstall(projectId: number): Promise<BedrockInstalledAddon> {
	return await invoke<BedrockInstalledAddon>('plugin:bedrock_addons|bedrock_addons_install', {
		projectId,
	})
}

export async function bedrockAddonsInstalled(): Promise<BedrockInstalledAddon[]> {
	return await invoke<BedrockInstalledAddon[]>('plugin:bedrock_addons|bedrock_addons_installed')
}

export async function bedrockAddonsRemove(projectId: number): Promise<void> {
	await invoke('plugin:bedrock_addons|bedrock_addons_remove', { projectId })
}
