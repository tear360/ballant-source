<template>
	<NewModal ref="modal" :on-hide="handleModalHide" width="min(62rem, calc(100vw - 2rem))">
		<template #title>
			<span class="text-lg font-extrabold text-contrast">
				{{ formatMessage(messages.browseTitle) }}
			</span>
		</template>

		<div class="flex min-w-0 flex-col gap-4">
			<div class="flex flex-wrap items-center gap-2">
				<Input
					v-model="search"
					:icon="SearchIcon"
					type="text"
					autocomplete="off"
					:spellcheck="false"
					size="medium"
					wrapper-class="grow min-w-48 !bg-transparent !shadow-[0_1px_1px_rgba(0,0,0,0.12)]"
					input-class="!text-sm"
					clearable
					:clear-label="formatMessage(commonMessages.clearButton)"
					:aria-label="formatMessage(messages.searchPlaceholder)"
					:placeholder="formatMessage(messages.searchPlaceholder)"
				/>
				<select
					v-model="order"
					class="h-10 rounded-xl border border-surface-5 bg-surface-2 px-3 text-sm font-medium text-contrast outline-none"
					:aria-label="formatMessage(messages.sortLabel)"
					@change="reload"
				>
					<option value="trending_24h">{{ formatMessage(messages.sortTrending24h) }}</option>
					<option value="trending_7d">{{ formatMessage(messages.sortTrending7d) }}</option>
					<option value="trending_30d">{{ formatMessage(messages.sortTrending30d) }}</option>
					<option value="most_used">{{ formatMessage(messages.sortMostUsed) }}</option>
					<option value="latest">{{ formatMessage(messages.sortLatest) }}</option>
				</select>
			</div>

			<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.sourceNote) }}</p>

			<div
				v-if="error"
				class="flex flex-col items-center gap-3 rounded-2xl border border-surface-5 p-8 text-center"
			>
				<p class="m-0 text-base font-medium text-contrast">
					{{ formatMessage(messages.errorTitle) }}
				</p>
				<Button type="outlined" :disabled="loading" @click="reload">
					{{ formatMessage(messages.retryButton) }}
				</Button>
			</div>

			<div v-else-if="loading && skins.length === 0" class="flex items-center justify-center py-16">
				<SpinnerIcon class="size-8 animate-spin text-secondary" />
			</div>

			<div
				v-else-if="filteredSkins.length === 0"
				class="flex items-center justify-center rounded-2xl border border-surface-5 p-12 text-center"
			>
				<p class="m-0 text-base text-secondary">{{ formatMessage(messages.empty) }}</p>
			</div>

			<div
				v-else
				class="grid max-h-[55vh] grid-cols-2 gap-3 overflow-y-auto pr-1 sm:grid-cols-4 lg:grid-cols-6"
			>
				<button
					v-for="skin in filteredSkins"
					:key="skin.id"
					type="button"
					class="group flex flex-col items-center gap-2 rounded-2xl border border-surface-5 bg-surface-2 p-2 text-center transition-colors hover:border-brand hover:bg-surface-3 disabled:cursor-wait disabled:opacity-60"
					:disabled="importingId === skin.id"
					@click="importSkin(skin)"
				>
					<div class="flex h-36 w-full items-center justify-center overflow-hidden rounded-xl bg-surface-1">
						<SpinnerIcon
							v-if="importedIds.includes(skin.id)"
							class="size-6 text-brand"
						/>
						<img
							v-else-if="previews[skin.id]"
							:src="previews[skin.id]"
							:alt="displayName(skin)"
							class="h-full w-full object-contain"
							draggable="false"
						/>
						<SpinnerIcon v-else class="size-5 animate-spin text-secondary" />
					</div>
					<span class="line-clamp-1 w-full text-xs font-semibold text-contrast">
						{{ displayName(skin) }}
					</span>
					<span
						v-if="importingId === skin.id"
						class="text-[11px] font-medium text-secondary"
					>
						{{ formatMessage(messages.importing) }}
					</span>
					<span v-else class="line-clamp-1 w-full text-[11px] text-secondary">
						{{ skin.tags.slice(0, 2).join(' · ') }}
					</span>
				</button>
			</div>

			<div class="flex justify-end">
				<Button v-if="hasMore" type="outlined" :disabled="loading" @click="loadMore">
					<SpinnerIcon v-if="loading" class="animate-spin" />
					{{ formatMessage(messages.loadMore) }}
				</Button>
			</div>
		</div>
	</NewModal>
</template>

<script setup lang="ts">
import { SearchIcon, SpinnerIcon } from '@modrinth/assets'
import {
	Button,
	commonMessages,
	defineMessages,
	injectNotificationManager,
	Input,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { computed, reactive, ref, useTemplateRef } from 'vue'

import {
	browse_online_skins,
	get_online_skin_preview,
	import_online_skin,
	type LibrarySkin,
	type OnlineSkin,
} from '@/helpers/skins.ts'

const PAGE_SIZE = 24

const messages = defineMessages({
	browseTitle: {
		id: 'app.skins.browse.title',
		defaultMessage: 'Skin library',
	},
	searchPlaceholder: {
		id: 'app.skins.browse.search-placeholder',
		defaultMessage: 'Search by name or tag',
	},
	sortLabel: {
		id: 'app.skins.browse.sort-label',
		defaultMessage: 'Sort skins',
	},
	sortTrending24h: {
		id: 'app.skins.browse.sort-trending-24h',
		defaultMessage: 'Trending (24 h)',
	},
	sortTrending7d: {
		id: 'app.skins.browse.sort-trending-7d',
		defaultMessage: 'Trending (7 days)',
	},
	sortTrending30d: {
		id: 'app.skins.browse.sort-trending-30d',
		defaultMessage: 'Trending (30 days)',
	},
	sortMostUsed: {
		id: 'app.skins.browse.sort-most-used',
		defaultMessage: 'Most used',
	},
	sortLatest: {
		id: 'app.skins.browse.sort-latest',
		defaultMessage: 'Newest',
	},
	sourceNote: {
		id: 'app.skins.browse.source-note',
		defaultMessage: 'Skins are fetched from laby.net. Click a skin to add it to your library.',
	},
	empty: {
		id: 'app.skins.browse.empty',
		defaultMessage: 'No skins found.',
	},
	errorTitle: {
		id: 'app.skins.browse.error',
		defaultMessage: 'Could not load skins from laby.net.',
	},
	retryButton: {
		id: 'app.skins.browse.retry',
		defaultMessage: 'Try again',
	},
	loadMore: {
		id: 'app.skins.browse.load-more',
		defaultMessage: 'Load more',
	},
	importing: {
		id: 'app.skins.browse.importing',
		defaultMessage: 'Adding...',
	},
	importError: {
		id: 'app.skins.browse.import-error',
		defaultMessage: 'Could not add this skin to your library.',
	},
})

const emit = defineEmits<{
	(event: 'imported', skin: LibrarySkin): void
}>()

const { formatMessage } = useVIntl()
const { addNotification } = injectNotificationManager()

const modal = useTemplateRef('modal')
const search = ref('')
const order = ref('trending_24h')
const skins = ref<OnlineSkin[]>([])
const previews = reactive<Record<string, string>>({})
const loading = ref(false)
const error = ref(false)
const hasMore = ref(true)
const importingId = ref<string | null>(null)
const importedIds = ref<string[]>([])
let requestToken = 0

const filteredSkins = computed(() => {
	const query = search.value.trim().toLowerCase()
	if (!query) return skins.value
	return skins.value.filter((skin) => {
		const haystack = [skin.name ?? '', skin.id, ...skin.tags].join(' ').toLowerCase()
		return haystack.includes(query)
	})
})

function displayName(skin: OnlineSkin) {
	return skin.name?.split(',')[0]?.trim() || `#${skin.id.slice(0, 8)}`
}

function loadPreviews(list: OnlineSkin[]) {
	for (const skin of list) {
		if (previews[skin.id]) continue
		void get_online_skin_preview(skin.id)
			.then((url) => {
				previews[skin.id] = url
			})
			.catch(() => {})
	}
}

async function fetchPage(offset: number, append: boolean) {
	const token = ++requestToken
	loading.value = true
	error.value = false
	try {
		const results = await browse_online_skins(order.value, offset, PAGE_SIZE)
		if (token !== requestToken) return
		const nextSkins = append ? [...skins.value] : []
		const knownIds = new Set(nextSkins.map((skin) => skin.id))
		for (const skin of results) {
			if (!knownIds.has(skin.id)) {
				knownIds.add(skin.id)
				nextSkins.push(skin)
			}
		}
		skins.value = nextSkins
		hasMore.value = results.length >= PAGE_SIZE
		loadPreviews(results)
	} catch {
		if (token !== requestToken) return
		error.value = true
		if (!append) skins.value = []
	} finally {
		if (token === requestToken) loading.value = false
	}
}

function reload() {
	skins.value = []
	hasMore.value = true
	void fetchPage(0, false)
}

function loadMore() {
	if (loading.value || !hasMore.value) return
	void fetchPage(skins.value.length, true)
}

async function importSkin(skin: OnlineSkin) {
	if (importingId.value) return
	if (importedIds.value.includes(skin.id)) return
	importingId.value = skin.id
	try {
		const librarySkin = await import_online_skin(skin.id, skin.name ?? null, skin.variant)
		importedIds.value = [...importedIds.value, skin.id]
		emit('imported', librarySkin)
	} catch (err) {
		addNotification({
			type: 'error',
			title: formatMessage(messages.importError),
			text: err instanceof Error ? err.message : String(err),
		})
	} finally {
		importingId.value = null
	}
}

function handleModalHide() {
	search.value = ''
	order.value = 'trending_24h'
	skins.value = []
	error.value = false
	hasMore.value = true
	requestToken++
	loading.value = false
}

function show(e: MouseEvent) {
	modal.value?.show(e)
	reload()
}

function hide() {
	modal.value?.hide()
}

defineExpose({ show, hide })
</script>
