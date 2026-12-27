<template>
	<div>
		<svg class="rotate outer" width="100%" height="100%" viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
			<circle
				cx="50"
				cy="50"
				r="44"
				fill="none"
				stroke="var(--color-brand)"
				stroke-width="6"
				stroke-linecap="round"
				stroke-dasharray="160 116"
			/>
		</svg>
		<svg class="rotate inner" width="100%" height="100%" viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
			<circle
				cx="50"
				cy="50"
				r="33"
				fill="none"
				stroke="var(--color-brand)"
				stroke-width="5"
				stroke-linecap="round"
				stroke-dasharray="90 118"
			/>
		</svg>
		<svg width="100%" height="100%" viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
			<path
				d="M38 30V70M38 30H50A11 11 0 0 1 50 52H38M38 52H54A9 9 0 0 1 54 70H38"
				fill="none"
				stroke="var(--color-brand)"
				stroke-width="8"
				stroke-linecap="round"
				stroke-linejoin="round"
			/>
		</svg>
	</div>
</template>

<style scoped>
div {
	height: 5rem;

	svg {
		width: 5rem;
		height: 5rem;
		position: absolute;
		&.rotate {
			animation: rotate 4s infinite linear;
			&.inner {
				animation: rotate 6s infinite linear reverse;
			}
		}
	}
}

@keyframes rotate {
	0% {
		transform: rotate(0);
	}
	100% {
		transform: rotate(360deg);
	}
}
</style>
