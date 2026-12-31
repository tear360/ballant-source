<script setup lang="ts">
import { BoxIcon, CompassIcon, PlusIcon, TrashIcon } from '@modrinth/assets'
import {
	Admonition,
	Button,
	defineMessages,
	EmptyState,
	IconButton,
	ListToolbar,
	useVIntl,
} from '@modrinth/ui'
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'

import {
	bedrockAddonsInstalled,
	bedrockAddonsRemove,
	type BedrockInstalledAddon,
} from '@/helpers/bedrock-addons'
import { cleanError } from '@/helpers/hosting'

const props = defineProps<{
	instanceId: string
}>()

const router = useRouter()
const { formatMessage } = useVIntl()

const messages = defineMessages({
	activateHint: {
		id: 'app.instance.bedrock.addons.activate-hint',
		defaultMessage:
			'Restart Minecraft Bedrock if it is open, then enable the addon in the pack settings of your world.',
	},
	searchPlaceholder: {
		id: 'app.instance.bedrock.addons.search-installed-placeholder',
		defaultMessage: 'Search addons...',
	},
	noContentInstalled: {
		id: 'content.page-layout.empty.no-content-installed',
		defaultMessage: 'No content installed',
	},
	emptyHint: {
		id: 'content.page-layout.empty.projects-hint',
		defaultMessage: 'Upload or browse for content to get started.',
	},
	browseContent: {
		id: 'content.page-layout.empty.browse-content',
		defaultMessage: 'Browse content',
	},
	installContent: {
		id: 'app.instance.bedrock.addons.install-content',
		defaultMessage: 'Install content',
	},
	noContentFound: {
		id: 'content.page-layout.no-content-found',
		defaultMessage: 'No content found.',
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

const filterQuery = ref('')
const installed = ref<BedrockInstalledAddon[]>([])
const actionError = ref('')
const confirmRemoveId = ref<number | null>(null)

const filteredInstalled = computed(() => {
	const query = filterQuery.value.trim().toLowerCase()
	if (!query) return installed.value
	return installed.value.filter(
		(addon) =>
			addon.title.toLowerCase().includes(query) ||
			(addon.author ?? '').toLowerCase().includes(query),
	)
})

function openBrowse() {
	void router.push({ path: '/browse/addon', query: { i: props.instanceId } })
}

async function loadInstalled() {
	try {
		installed.value = await bedrockAddonsInstalled()
	} catch (error) {
		actionError.value = cleanError(error)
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

onMounted(() => {
	void loadInstalled()
})
</script>

<template>
	<div class="flex flex-col gap-4 pb-6">
		<Admonition type="info" class="shadow-none">
			{{ formatMessage(messages.activateHint) }}
		</Admonition>

		<Admonition v-if="actionError" type="critical" class="shadow-none">
			{{ actionError }}
		</Admonition>

		<template v-if="installed.length > 0">
			<ListToolbar
				v-model:search="filterQuery"
				:search-placeholder="formatMessage(messages.searchPlaceholder)"
				:search-label="formatMessage(messages.searchPlaceholder)"
			>
				<template #controls>
					<Button type="colored" color="brand" @click="openBrowse">
						<PlusIcon />
						{{ formatMessage(messages.installContent) }}
					</Button>
				</template>
			</ListToolbar>

			<div
				v-if="!filteredInstalled.length"
				class="rounded-xl bg-surface-2 p-4 text-center text-sm text-secondary"
			>
				{{ formatMessage(messages.noContentFound) }}
			</div>
			<div v-else class="flex flex-col gap-3">
				<div
					v-for="addon in filteredInstalled"
					:key="addon.project_id"
					class="card-surface flex items-center gap-3 rounded-xl p-3"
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
						<BoxIcon class="size-5 text-brand" />
					</div>
					<div class="min-w-0 flex-1">
						<div class="truncate font-semibold text-contrast">{{ addon.title }}</div>
						<div class="mt-0.5 flex flex-wrap items-center gap-1.5 text-xs text-secondary">
							<span v-if="addon.author">{{ addon.author }}</span>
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
		</template>

		<EmptyState
			v-else
			:icon="BoxIcon"
			:heading="formatMessage(messages.noContentInstalled)"
			:description="formatMessage(messages.emptyHint)"
		>
			<template #actions>
				<Button type="colored" color="brand" size="lg" @click="openBrowse">
					<CompassIcon />
					{{ formatMessage(messages.browseContent) }}
				</Button>
			</template>
		</EmptyState>
	</div>
</template>
