<script setup lang="ts">
import {
	ArrowUpDownIcon,
	CheckIcon,
	DownloadIcon,
	PackageIcon,
	SearchIcon,
	SpinnerIcon,
	TrashIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	defineMessages,
	IconButton,
	ListToolbar,
	SelectMenu,
	type SelectMenuOption,
	useVIntl,
} from '@modrinth/ui'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'

import {
	bedrockAddonsInstall,
	bedrockAddonsInstalled,
	bedrockAddonsRemove,
	bedrockAddonsSearch,
	type BedrockAddonHit,
	type BedrockInstalledAddon,
} from '@/helpers/bedrock-addons'
import { cleanError } from '@/helpers/hosting'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	title: {
		id: 'app.instance.bedrock.addons.title',
		defaultMessage: 'Addons Bedrock',
	},
	description: {
		id: 'app.instance.bedrock.addons.description',
		defaultMessage:
			'Search and install Minecraft Bedrock addons from CurseForge. They are added to the game automatically.',
	},
	activateHint: {
		id: 'app.instance.bedrock.addons.activate-hint',
		defaultMessage:
			'Restart Minecraft Bedrock if it is open, then enable the addon in the pack settings of your world.',
	},
	browseTitle: {
		id: 'app.instance.bedrock.addons.browse-title',
		defaultMessage: 'CurseForge addons',
	},
	searchPlaceholder: {
		id: 'app.instance.bedrock.addons.search-placeholder',
		defaultMessage: 'Search addons...',
	},
	sortLabel: {
		id: 'app.instance.bedrock.addons.sort-label',
		defaultMessage: 'Sort addons',
	},
	sortPopularity: {
		id: 'app.instance.bedrock.addons.sort-popularity',
		defaultMessage: 'Popularity',
	},
	sortDownloads: {
		id: 'app.instance.bedrock.addons.sort-downloads',
		defaultMessage: 'Downloads',
	},
	sortUpdated: {
		id: 'app.instance.bedrock.addons.sort-updated',
		defaultMessage: 'Last updated',
	},
	searchEmpty: {
		id: 'app.instance.bedrock.addons.search-empty',
		defaultMessage: 'No addons found.',
	},
	downloads: {
		id: 'app.instance.bedrock.addons.downloads',
		defaultMessage: '{count} downloads',
	},
	install: {
		id: 'app.instance.bedrock.addons.install',
		defaultMessage: 'Install',
	},
	installing: {
		id: 'app.instance.bedrock.addons.installing',
		defaultMessage: 'Installing...',
	},
	installedState: {
		id: 'app.instance.bedrock.addons.installed-state',
		defaultMessage: 'Installed',
	},
	installedTitle: {
		id: 'app.instance.bedrock.addons.installed-title',
		defaultMessage: 'Installed addons',
	},
	installedEmpty: {
		id: 'app.instance.bedrock.addons.installed-empty',
		defaultMessage: 'No addons installed yet.',
	},
	resourcePack: {
		id: 'app.instance.bedrock.addons.resource-pack',
		defaultMessage: 'Resource',
	},
	behaviorPack: {
		id: 'app.instance.bedrock.addons.behavior-pack',
		defaultMessage: 'Behavior',
	},
	remove: {
		id: 'app.instance.bedrock.addons.remove',
		defaultMessage: 'Remove',
	},
	removeConfirm: {
		id: 'app.instance.bedrock.addons.remove-confirm',
		defaultMessage: 'Click again to remove',
	},
})

const SEARCH_PAGE_SIZE = 20

const searchQuery = ref('')
const searchSort = ref<'popularity' | 'downloads' | 'updated'>('popularity')
const searchPage = ref(1)
const searchResults = ref<BedrockAddonHit[]>([])
const searchTotal = ref(0)
const searchLoading = ref(false)
const searchError = ref('')
const actionError = ref('')
const installingId = ref<number | null>(null)
const installed = ref<BedrockInstalledAddon[]>([])
const confirmRemoveId = ref<number | null>(null)
let searchTimer: ReturnType<typeof setTimeout> | undefined
let searchRequest = 0

const searchSortOptions = computed<SelectMenuOption<'popularity' | 'downloads' | 'updated'>[]>(
	() => [
		{ value: 'popularity', label: formatMessage(messages.sortPopularity) },
		{ value: 'downloads', label: formatMessage(messages.sortDownloads) },
		{ value: 'updated', label: formatMessage(messages.sortUpdated) },
	],
)
const searchPageCount = computed(() => Math.max(1, Math.ceil(searchTotal.value / SEARCH_PAGE_SIZE)))
const installedIds = computed(() => new Set(installed.value.map((addon) => addon.project_id)))

function formatDownloads(count: number): string {
	return count.toLocaleString('fr-FR')
}

async function searchAddons() {
	searchLoading.value = true
	searchError.value = ''
	const request = ++searchRequest
	try {
		const result = await bedrockAddonsSearch(searchQuery.value, {
			sort: searchSort.value,
			offset: (searchPage.value - 1) * SEARCH_PAGE_SIZE,
		})
		if (request !== searchRequest) return
		searchResults.value = result.hits
		searchTotal.value = result.total_hits
	} catch (error) {
		if (request !== searchRequest) return
		searchError.value = cleanError(error)
		searchResults.value = []
		searchTotal.value = 0
	} finally {
		if (request === searchRequest) searchLoading.value = false
	}
}

function scheduleSearch(delay = 350) {
	clearTimeout(searchTimer)
	searchTimer = setTimeout(() => void searchAddons(), delay)
}

function onSearchSortChange() {
	searchPage.value = 1
	scheduleSearch(0)
}

function onSearchPageChange(page: number) {
	searchPage.value = page
	void searchAddons()
}

async function loadInstalled() {
	try {
		installed.value = await bedrockAddonsInstalled()
	} catch (error) {
		actionError.value = cleanError(error)
	}
}

async function installAddon(hit: BedrockAddonHit) {
	if (installingId.value !== null) return
	actionError.value = ''
	installingId.value = hit.project_id
	try {
		await bedrockAddonsInstall(hit.project_id)
		await loadInstalled()
	} catch (error) {
		actionError.value = cleanError(error)
	} finally {
		installingId.value = null
	}
}

async function removeAddon(addon: BedrockInstalledAddon) {
	if (confirmRemoveId.value !== addon.project_id) {
		confirmRemoveId.value = addon.project_id
		setTimeout(() => {
			if (confirmRemoveId.value === addon.project_id) confirmRemoveId.value = null
		}, 3000)
		return
	}
	confirmRemoveId.value = null
	actionError.value = ''
	try {
		await bedrockAddonsRemove(addon.project_id)
		await loadInstalled()
	} catch (error) {
		actionError.value = cleanError(error)
	}
}

watch(searchQuery, () => {
	searchPage.value = 1
	scheduleSearch()
})
watch(searchSort, onSearchSortChange)

onMounted(() => {
	void loadInstalled()
	void searchAddons()
})
onUnmounted(() => clearTimeout(searchTimer))
</script>

<template>
	<div class="flex flex-col gap-4">
		<div class="card-surface flex flex-col gap-2 rounded-[20px] border-surface-5 p-5">
			<p class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.title) }}
			</p>
			<p class="m-0 text-base text-secondary">
				{{ formatMessage(messages.description) }}
			</p>
			<p class="m-0 text-sm text-secondary">
				{{ formatMessage(messages.activateHint) }}
			</p>
		</div>

		<Admonition v-if="actionError" type="critical" class="shadow-none">
			{{ actionError }}
		</Admonition>

		<div class="card-surface flex flex-col gap-4 rounded-[20px] border-surface-5 p-5">
			<div class="flex items-center gap-2">
				<SearchIcon class="size-4 text-brand" />
				<h3 class="m-0 text-base font-bold text-contrast">
					{{ formatMessage(messages.browseTitle) }}
				</h3>
				<SpinnerIcon v-if="searchLoading" class="size-4 animate-spin text-secondary" />
			</div>

			<ListToolbar
				v-model:search="searchQuery"
				:search-placeholder="formatMessage(messages.searchPlaceholder)"
				:search-label="formatMessage(messages.searchPlaceholder)"
				:search-maxlength="64"
				:page="searchPage"
				:page-count="searchPageCount"
				@switch-page="onSearchPageChange"
			>
				<template #controls>
					<SelectMenu
						v-model="searchSort"
						:options="searchSortOptions"
						:icon="ArrowUpDownIcon"
						:label="formatMessage(messages.sortLabel)"
					/>
				</template>
			</ListToolbar>

			<Admonition v-if="searchError" type="critical" class="shadow-none">
				{{ searchError }}
			</Admonition>
			<div
				v-if="searchLoading && !searchResults.length"
				class="flex items-center justify-center gap-2 p-4 text-sm text-secondary"
			>
				<SpinnerIcon class="size-4 animate-spin" />
			</div>
			<div
				v-else-if="!searchError && !searchResults.length"
				class="rounded-xl bg-surface-2 p-4 text-center text-sm text-secondary"
			>
				{{ formatMessage(messages.searchEmpty) }}
			</div>
			<div v-else-if="searchResults.length" class="flex flex-col gap-3">
				<div
					v-for="hit in searchResults"
					:key="hit.project_id"
					class="flex items-start gap-3 rounded-xl border border-surface-4 bg-bg-raised p-3"
				>
					<img
						v-if="hit.icon_url"
						:src="hit.icon_url"
						alt=""
						class="size-12 shrink-0 rounded-xl bg-button-bg object-cover"
					/>
					<div
						v-else
						class="flex size-12 shrink-0 items-center justify-center rounded-xl bg-button-bg"
					>
						<PackageIcon class="size-6 text-brand" />
					</div>
					<div class="min-w-0 flex-1">
						<div class="flex flex-wrap items-center gap-2">
							<span class="min-w-0 truncate font-bold text-contrast">{{ hit.title }}</span>
							<span v-if="hit.author" class="text-xs text-secondary">{{ hit.author }}</span>
						</div>
						<p class="m-0 mt-0.5 text-sm text-secondary">{{ hit.description }}</p>
						<div class="mt-1.5 flex flex-wrap items-center gap-2 text-xs text-secondary">
							<span>
								{{ formatMessage(messages.downloads, { count: formatDownloads(hit.downloads) }) }}
							</span>
							<span
								v-for="tag in hit.categories.slice(0, 3)"
								:key="tag"
								class="rounded-full bg-surface-4 px-2 py-0.5 font-semibold text-contrast"
							>
								{{ tag }}
							</span>
						</div>
					</div>
					<Button
						v-if="installedIds.has(hit.project_id)"
						type="outlined"
						color="green"
						size="sm"
						class="pointer-events-none shrink-0"
					>
						<CheckIcon />
						{{ formatMessage(messages.installedState) }}
					</Button>
					<Button
						v-else
						type="outlined"
						color="green"
						size="sm"
						class="shrink-0"
						:loading="installingId === hit.project_id"
						:disabled="installingId !== null && installingId !== hit.project_id"
						@click="installAddon(hit)"
					>
						<DownloadIcon v-if="installingId !== hit.project_id" />
						{{
							formatMessage(
								installingId === hit.project_id ? messages.installing : messages.install,
							)
						}}
					</Button>
				</div>
			</div>
		</div>

		<div class="card-surface flex flex-col gap-3 rounded-[20px] border-surface-5 p-5">
			<h3 class="m-0 text-base font-bold text-contrast">
				{{ formatMessage(messages.installedTitle) }}
			</h3>
			<div
				v-if="!installed.length"
				class="rounded-xl bg-surface-2 p-4 text-center text-sm text-secondary"
			>
				{{ formatMessage(messages.installedEmpty) }}
			</div>
			<div
				v-for="addon in installed"
				:key="addon.project_id"
				class="flex items-center gap-3 rounded-xl border border-surface-4 bg-bg-raised p-3"
			>
				<img
					v-if="addon.icon_url"
					:src="addon.icon_url"
					alt=""
					class="size-10 shrink-0 rounded-xl bg-button-bg object-cover"
				/>
				<div
					v-else
					class="flex size-10 shrink-0 items-center justify-center rounded-xl bg-button-bg"
				>
					<PackageIcon class="size-5 text-brand" />
				</div>
				<div class="min-w-0 flex-1">
					<div class="truncate font-semibold text-contrast">{{ addon.title }}</div>
					<div class="mt-0.5 flex flex-wrap items-center gap-1.5 text-xs text-secondary">
						<span
							v-for="pack in addon.packs"
							:key="`${pack.kind}:${pack.dir_name}`"
							class="rounded-full bg-surface-4 px-2 py-0.5 font-semibold text-contrast"
						>
							{{
								formatMessage(
									pack.kind === 'resource' ? messages.resourcePack : messages.behaviorPack,
								)
							}}
						</span>
					</div>
				</div>
				<IconButton
					type="quiet"
					color="red"
					size="sm"
					:label="
						formatMessage(
							confirmRemoveId === addon.project_id ? messages.removeConfirm : messages.remove,
						)
					"
					@click="removeAddon(addon)"
				>
					<TrashIcon class="size-4" />
				</IconButton>
			</div>
		</div>
	</div>
</template>
