// DOM 引用与弹出层工具
export const $ = (id) => document.getElementById(id);

export const canvasEl = $('canvas');

export const dom = {
    sourceSelector: $('source-selector'),
    sourceDot: $('source-dot'),
    sourceName: $('source-name'),
    sourcePopup: $('source-popup'),
    offlineOverlay: $('offline-overlay'),
    offlineDeviceName: $('offline-device-name'),
    offlineTime: $('offline-time'),
};

// 展示槽容器统一入口。
// 注意：控制面板里的 <div class="layout-slot" data-slot="N"> 与展示槽同名，
// 用 [data-slot] 查询会依赖 DOM 顺序，这里一律按 id 取，消除歧义。
export function displaySlotEl(index) {
    return $('slot-' + index);
}

// 模块实际挂载的容器：槽 0 是可滚动子容器，其余直接挂在槽上
export function slotContentEl(index) {
    return index === 0 ? $('slot-scroll-0') : $('slot-' + index);
}

export function openPopup(popup, triggerEl, direction) {
    document.querySelectorAll('.popup.open').forEach((p) => p.classList.remove('open'));
    const rect = triggerEl.getBoundingClientRect();
    popup.style.position = 'fixed';
    popup.style.left = rect.left + 'px';
    if (direction === 'down') {
        popup.style.top = rect.bottom + 4 + 'px';
        popup.style.bottom = 'auto';
    } else {
        popup.style.bottom = (window.innerHeight - rect.top + 4) + 'px';
        popup.style.top = 'auto';
    }
    popup.classList.add('open');
}
