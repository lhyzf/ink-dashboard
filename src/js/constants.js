// 全局常量：屏幕定义、画布尺寸、图表面板、模块元数据
export const SCREENS = [
    { id: 'screen-dashboard', name: '仪表盘' },
    { id: 'screen-clock', name: '时钟' },
];

export const WEEKDAYS = ['星期日', '星期一', '星期二', '星期三', '星期四', '星期五', '星期六'];

export const DW = 1280, DH = 720;
export const CHART_H = 190;
export const MAX_POINTS = 60;

export const OFFLINE_THRESHOLD = 10;
export const DS_BALANCE_INTERVAL = 15 * 60 * 1000;

export const LAYOUT_DEFAULT_KEY = '__default__';

export const MODULE_DEFS = {
    'cpu-chart': { type: 'chart', title: 'CPU', item: 'cpu' },
    'gpu-chart': { type: 'chart', title: 'GPU', item: 'gpu' },
    'mem-chart': { type: 'chart', title: 'MEMORY', item: 'mem' },
    'net-chart': { type: 'chart', title: 'NETWORK', item: 'net', needsIface: true },
    'cpu-text': { type: 'text', title: 'CPU', item: 'cpu' },
    'gpu-text': { type: 'text', title: 'GPU', item: 'gpu' },
    'mem-text': { type: 'text', title: 'MEMORY', item: 'mem' },
    'disk-text': { type: 'text', title: 'DISK', item: 'disk', needsDisk: true },
    'net-text': { type: 'text', title: 'NETWORK', item: 'net', needsIface: true },
};

export const CHART_ITEMS = ['cpu', 'gpu', 'mem', 'net'];
export const TEXT_ITEMS = ['cpu', 'gpu', 'mem', 'disk', 'net'];

export const ITEM_LABELS = { cpu: 'CPU', gpu: 'GPU', mem: 'MEMORY', disk: 'DISK', net: 'NETWORK' };
