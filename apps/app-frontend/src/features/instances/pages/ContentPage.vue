<template>
	<ReadyTransition :pending="loading">
		<div
			v-if="isBedrockInstance(instance)"
			class="card-surface flex flex-col gap-2 rounded-[20px] border-surface-5 p-5"
		>
			<p class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.bedrockTitle) }}
			</p>
			<p class="m-0 text-base text-secondary">
				{{ formatMessage(messages.bedrockDescription) }}
			</p>
		</div>
		<ContentPageLayout v-else :highlighted-item-id="highlightedItemId">
			<template #modals="{ switchVersion }">
				<SyncedContentModal ref="syncedContentModal" />
				<UnknownFileWarningModal
					ref="unknownFileWarningModal"
					mode="mod"
					:file-name="unknownFileName"
					:offer-sandbox="offerSandbox"
					@cancel="resolveUnknownFileWarning(false)"
					@continue="handleUnknownFileContinue"
					@sandbox="handleUnknownFileSandbox"
				/>
				<ManagedContentModal
					ref="managedContentModal"
					:header="managedContentModalHeader"
					:source-name="managed?.card.manager.name"
					:source-icon-url="managed?.card.manager.iconUrl"
					:enable-toggle="!isServerInstance && !isSharedMember && !isContentLocked"
					:action-disabled="isBlocking || isInstanceBusy"
					override-files
					:get-overflow-options="menu"
					:switch-version="
						isServerInstance || isSharedMember || isContentLocked ? undefined : switchVersion
					"
					@update:enabled="toggleManagedItem"
					@bulk:enable="(items) => toggleManagedItems(items, true)"
					@bulk:disable="(items) => toggleManagedItems(items, false)"
				/>
				<ConfirmDisableModal
					ref="managedDisableConfirmModal"
					:count="pendingManagedDisableItems.length"
					item-type="project"
					:warning="policy.disableWarning(pendingManagedDisableItems)"
					:action-disabled="isInstanceBusy"
					@disable="confirmManagedDisable"
				/>
				<ExportModal
					v-if="installedItems.length > 0 && !instance.quarantined"
					ref="exportModal"
					:instance="instance"
				/>
			</template>
		</ContentPageLayout>
	</ReadyTransition>
</template>

<script setup lang="ts">
import {
	ConfirmDisableModal,
	ContentPageLayout,
	defineMessages,
	ManagedContentModal,
	provideContentManager,
	ReadyTransition,
	UnknownFileWarningModal,
	useVIntl,
} from '@modrinth/ui'
import { ref } from 'vue'

import ExportModal from '@/components/ui/ExportModal.vue'
import SyncedContentModal from '@/components/ui/instance/SyncedContentModal.vue'
import { isBedrockInstance } from '@/features/instances/bedrock'
import { useInstanceContentManager } from '@/features/instances/content/use-instance-content-manager'

const messages = defineMessages({
	bedrockTitle: {
		id: 'app.instance.bedrock.title',
		defaultMessage: 'Minecraft Bedrock',
	},
	bedrockDescription: {
		id: 'app.instance.bedrock.description',
		defaultMessage:
			'Minecraft Bedrock is installed and updated by the Microsoft Store. This instance cannot be modified; use Play to launch the game.',
	},
})

const { formatMessage } = useVIntl()

const {
	context,
	instance,
	installedItems,
	loading,
	highlightedItemId,
	isInstanceBusy,
	isContentLocked,
	isSharedMember,
	isServerInstance,
	isBlocking,
	policy,
	syncedContentModal,
	managedContentModal,
	managedState,
	upload,
	menu,
} = useInstanceContentManager()

provideContentManager(context)

const {
	managedDisableConfirmModal,
	pendingManagedDisableItems,
	managed,
	managedContentModalHeader,
	toggleManagedItem,
	toggleManagedItems,
	confirmManagedDisable,
} = managedState

const {
	unknownFileWarningModal,
	unknownFileName,
	offerSandbox,
	resolveUnknownFileWarning,
	handleUnknownFileContinue,
	handleUnknownFileSandbox,
} = upload

const exportModal = ref(null)
</script>
