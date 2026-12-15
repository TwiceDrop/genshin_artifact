<template>
    <div>
        <label class="root" :class="{ over: isDragover, disabled }"
            @dragenter.prevent="isDragover = !disabled"
            @dragleave.prevent="isDragover = false"
            @dragover.prevent
            @drop.prevent="handleDrop"
        >
            <span class="center-div">
                <i-fa6-solid-upload aria-hidden="true" />
                <span>点击，或拖拽上传</span>
            </span>
            <input type="file" class="file-input" :accept="accept" :disabled="disabled"
                @change="handleSelectFile" />
        </label>
        <p v-if="file" class="filename">{{ file.name }}</p>
    </div>
</template>

<script setup lang="ts">
import { ref } from "vue"

const props = defineProps<{
    file: File | null
    accept?: string
    disabled?: boolean
}>()
const emit = defineEmits<{ (event: 'update:file', value: File | null): void }>()

const isDragover = ref(false)

function handleSelectFile(event: Event) {
    const input = event.currentTarget as HTMLInputElement
    const selected = input.files?.[0]
    // Keep the File in Vue only, so selecting the same path after a drop still fires change.
    input.value = ""
    if (selected) emit('update:file', selected)
}

function handleDrop(event: DragEvent) {
    isDragover.value = false
    const selected = event.dataTransfer?.files[0]
    if (!props.disabled && selected) emit('update:file', selected)
}

function getReadPromise(): Promise<string> {
    return new Promise((resolve, reject) => {
        if (!props.file) {
            reject("未选择文件")
            return
        }

        try {
            let fileReader = new FileReader()

            fileReader.onload = result => {
                if (result.target) {
                    resolve(result.target.result as string)
                }
            }
            fileReader.onerror = error => {
                reject(error)
            }

            fileReader.readAsText(props.file)
        } catch(e) {
            reject(e)
        }
    })
}

defineExpose({
    getReadPromise
})
</script>

<style scoped lang="scss">
.root {
    position: relative;
    box-sizing: border-box;
    width: 100%;
    background: var(--cx-card);
    border: 1px dashed #d9d9d9;
    height: 180px;
    border-radius: 5px;
    display: flex;
    align-items: center;
    justify-content: center;

    &.disabled {
        opacity: .5;
    }

    &:focus-within {
        outline: 2px solid var(--cx-gold);
        outline-offset: 2px;
    }

    &:not(.disabled):hover {
        border: 1px dashed var(--cx-gold);
    }

    &.over {
        border: 1px dashed var(--cx-gold);
        background-color: rgba(32, 159, 255, .06);
    }

    .center-div {
        //text-align: center;
        display: flex;
        flex-direction: column;
        align-items: center;
        //justify-content: center;
        pointer-events: none;

        svg {
            width: 30px;
            height: 30px;
            color: var(--cx-dim);
        }

        span {
            font-size: 14px;
            color: var(--cx-dim);
            margin-top: 8px;
        }
    }
}

.filename {
    font-size: 12px;
    color: var(--cx-dim);
    margin: 0;
    height: 28px;
    line-height: 28px;
}

.file-input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    cursor: pointer;
    &:disabled { cursor: not-allowed; }
}
</style>
