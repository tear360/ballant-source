<template>
	<svg
		xmlns="http://www.w3.org/2000/svg"
		viewBox="0 0 640 100"
		role="img"
		aria-label="Ballant"
		:class="{ animate }"
	>
		<rect x="4" y="4" width="92" height="92" rx="24" fill="var(--color-brand)" />
		<path
			d="M36 28V72M36 28H50A12 12 0 0 1 50 52H36M36 52H54A10 10 0 0 1 54 72H36"
			fill="none"
			stroke="#ffffff"
			stroke-width="10"
			stroke-linecap="round"
			stroke-linejoin="round"
		/>
		<circle cx="74" cy="26" r="8" fill="#ffb648" class="ball" />
		<text
			x="122"
			y="74"
			fill="currentColor"
			font-family="ui-sans-serif, system-ui, 'Segoe UI', 'Helvetica Neue', Arial, sans-serif"
			font-size="76"
			font-weight="800"
			letter-spacing="-2"
		>
			Ballant
		</text>
	</svg>
</template>

<script setup>
defineProps({
	animate: {
		type: Boolean,
		default: false,
	},
})
</script>

<style scoped>
.animate .ball {
	animation: ball-bounce 1.2s ease-in-out infinite;
}

@keyframes ball-bounce {
	0%,
	100% {
		transform: translateY(0);
	}
	50% {
		transform: translateY(-6px);
	}
}
</style>
