<script setup lang="ts">
import { NewModal, defineMessages, Button, useVIntl } from '@modrinth/ui'
import { ref } from 'vue'

import type { HostingServer } from '@/helpers/hosting'

const { formatMessage } = useVIntl()
const modal = ref<InstanceType<typeof NewModal> | null>(null)
const servers = ref<HostingServer[]>([])
let resolveSelection: ((server: HostingServer | null) => void) | null = null
let selection: HostingServer | null = null

const messages = defineMessages({
	header: { id: 'app.browse.hosting-picker.title', defaultMessage: 'Choisir un serveur' },
	description: {
		id: 'app.browse.hosting-picker.description',
		defaultMessage: 'Sélectionne le serveur Ballant où installer ce contenu.',
	},
	cancel: { id: 'app.browse.hosting-picker.cancel', defaultMessage: 'Annuler' },
})

function show(options: HostingServer[]): Promise<HostingServer | null> {
	servers.value = options
	selection = null
	if (!modal.value) return Promise.resolve(null)
	return new Promise((resolve) => {
		resolveSelection = resolve
		modal.value?.show()
	})
}

function choose(server: HostingServer) {
	selection = server
	modal.value?.hide()
}

function onHide() {
	resolveSelection?.(selection)
	resolveSelection = null
	selection = null
}

defineExpose({ show })
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		width="min(32rem, calc(100vw - 2rem))"
		max-width="32rem"
		:on-hide="onHide"
	>
		<div class="flex flex-col gap-3">
			<p class="m-0 text-secondary">{{ formatMessage(messages.description) }}</p>
			<Button
				v-for="server in servers"
				:key="server.id"
				type="base"
				class="h-auto w-full justify-start"
				@click="choose(server)"
			>
				<span class="flex min-w-0 flex-col items-start">
					<span class="truncate font-semibold">{{ server.name }}</span>
					<span class="text-xs text-secondary"
						>{{ server.software }} · {{ server.mc_version }}</span
					>
				</span>
			</Button>
			<Button type="quiet" class="self-end" @click="modal?.hide()">
				{{ formatMessage(messages.cancel) }}
			</Button>
		</div>
	</NewModal>
</template>
