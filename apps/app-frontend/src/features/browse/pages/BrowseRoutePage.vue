<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'
import { useRoute } from 'vue-router'

import { isBedrockInstance } from '@/features/instances/bedrock'
import BedrockBrowsePage from '@/features/instances/bedrock/BedrockBrowsePage.vue'
import { instanceDetailQueryOptions } from '@/features/instances/queries'
import type { GameInstance } from '@/helpers/types'

import BrowsePage from './BrowsePage.vue'

const route = useRoute()
const instanceId = computed(() => String(route.query.i ?? ''))
const instanceQuery = useQuery(
	computed(() => ({
		...instanceDetailQueryOptions(instanceId.value),
		enabled: !!instanceId.value,
	})),
)

let initialInstance: GameInstance | null = null
if (instanceId.value) {
	try {
		initialInstance = (await instanceQuery.suspense()) ?? null
	} catch {
		initialInstance = null
	}
}

const instance = computed(() => instanceQuery.data.value ?? initialInstance)
const bedrockInstance = computed(() => (isBedrockInstance(instance.value) ? instance.value : null))
</script>

<template>
	<BedrockBrowsePage v-if="bedrockInstance" :instance="bedrockInstance" />
	<BrowsePage v-else />
</template>
