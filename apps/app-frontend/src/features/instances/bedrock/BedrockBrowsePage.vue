<script setup lang="ts">
import { ArrowUpDownIcon, CheckIcon, PlusIcon, SpinnerIcon } from '@modrinth/assets'
import {
	Admonition,
	BrowseInstallHeader,
	Button,
	commonMessages,
	defineMessages,
	ListToolbar,
	LoadingIndicator,
	ProjectCard,
	ProjectCardList,
	SelectMenu,
	type SelectMenuOption,
	useVIntl,
} from '@modrinth/ui'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings.ts'
import StickyBrowseHeader from '@/features/browse/StickyBrowseHeader.vue'
import { useBrowseBreadcrumbs } from '@/features/browse/use-browse-breadcrumbs'
import InstanceHeaderBadges from '@/features/instances/InstanceHeaderBadges.vue'
import InstanceMetadataItems from '@/features/instances/InstanceMetadataItems.vue'
import {
	type BedrockAddonHit,
	bedrockAddonsInstall,
	bedrockAddonsInstalled,
	bedrockAddonsSearch,
	type BedrockInstalledAddon,
} from '@/helpers/bedrock-addons'
import { cleanError } from '@/helpers/hosting'
import { getInstanceIconUrl } from '@/helpers/instance'
import type { GameInstance } from '@/helpers/types'
import { openExternalUrl } from '@/platform/external-links'

const props = defineProps<{
	instance: GameInstance
}>()

const { formatMessage } = useVIntl()
const appSettings = useAppSettings()

const messages = defineMessages({
	backToInstance: {
		id: 'app.browse.back-to-instance',
		defaultMessage: 'Back to instance',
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
})

const SEARCH_PAGE_SIZE = 20

const target = computed(() => ({
	name: props.instance.name,
	iconSrc: getInstanceIconUrl(props.instance.icon_path),
	tintBy: props.instance.id,
	heading: formatMessage(commonMessages.installingContentLabel),
	back: {
		to: `/instance/${encodeURIComponent(props.instance.id)}`,
		label: formatMessage(messages.backToInstance),
	},
}))

useBrowseBreadcrumbs({
	instance: computed(() => props.instance),
	serverName: computed(() => undefined),
	serverBackUrl: computed(() => `/instance/${encodeURIComponent(props.instance.id)}`),
})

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

watch(searchQuery, () => {
	searchPage.value = 1
	scheduleSearch()
})
watch(searchSort, () => {
	searchPage.value = 1
	scheduleSearch(0)
})

onMounted(() => {
	void loadInstalled()
	void searchAddons()
})
onUnmounted(() => clearTimeout(searchTimer))
</script>

<template>
	<div class="flex flex-col gap-2 p-6">
		<StickyBrowseHeader class="mb-2">
			<BrowseInstallHeader
				:target="target"
				:skip-leave-prompt="appSettings.skipNonEssentialWarnings"
			>
				<template #badges>
					<InstanceHeaderBadges :instance="instance" />
				</template>
				<template #metadata>
					<InstanceMetadataItems
						:instance="instance"
						:show-instance-play-time="appSettings.showPlayTime"
					/>
				</template>
			</BrowseInstallHeader>
		</StickyBrowseHeader>

		<div class="flex flex-col gap-4">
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

			<Admonition v-if="searchError || actionError" type="critical" class="shadow-none">
				{{ searchError || actionError }}
			</Admonition>

			<section v-if="searchLoading && !searchResults.length" class="flex justify-center p-4">
				<LoadingIndicator />
			</section>
			<section
				v-else-if="!searchError && !searchResults.length"
				class="p-4 text-center text-secondary"
			>
				<p class="m-0">{{ formatMessage(messages.searchEmpty) }}</p>
			</section>
			<ProjectCardList v-else layout="list">
				<ProjectCard
					v-for="hit in searchResults"
					:key="hit.project_id"
					layout="list"
					:link="hit.page_url ? () => void openExternalUrl(hit.page_url!) : undefined"
					:title="hit.title"
					:icon-url="hit.icon_url ?? undefined"
					:author="hit.author ? { name: hit.author } : undefined"
					:summary="hit.description"
					:tags="hit.categories"
					:downloads="hit.downloads"
					:date-updated="hit.date_updated ?? undefined"
				>
					<template #actions>
						<Button
							v-if="installedIds.has(hit.project_id)"
							type="outlined"
							color="brand"
							disabled
							@click.stop
						>
							<CheckIcon />
							{{ formatMessage(commonMessages.installedLabel) }}
						</Button>
						<Button
							v-else
							type="outlined"
							color="brand"
							:disabled="installingId !== null && installingId !== hit.project_id"
							@click.stop="installAddon(hit)"
						>
							<SpinnerIcon v-if="installingId === hit.project_id" class="animate-spin" />
							<PlusIcon v-else />
							{{
								formatMessage(
									installingId === hit.project_id
										? commonMessages.installingLabel
										: commonMessages.installButton,
								)
							}}
						</Button>
					</template>
				</ProjectCard>
			</ProjectCardList>
		</div>
	</div>
</template>
