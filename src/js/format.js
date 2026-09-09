// 纯函数工具：格式化与时间计算
export const pad2 = (n) => String(n).padStart(2, '0');

export function fmtGB(b) { return b ? (b / 1073741824).toFixed(1) : '0'; }

export function fmtBytesUnit(b) {
    if (!b) return ['0', 'KB'];
    const kb = b / 1024;
    if (kb < 1024) return [kb.toFixed(1), 'KB'];
    const mb = kb / 1024;
    if (mb < 1024) return [mb.toFixed(1), 'MB'];
    return [(mb / 1024).toFixed(1), 'GB'];
}

export function parseTime(str) {
    const parts = String(str).split(':').map(Number);
    return { h: parts[0] || 0, m: parts[1] || 0 };
}

export function timeToMinutes(t) {
    return t.h * 60 + t.m;
}

export function isTimeInRange(now, start, end) {
    const nowMin = now.h * 60 + now.m;
    const startMin = timeToMinutes(start);
    const endMin = timeToMinutes(end);
    if (startMin <= endMin) {
        return nowMin >= startMin && nowMin < endMin;
    }
    return nowMin >= startMin || nowMin < endMin;
}

export function dotColor(ts) {
    const age = (Date.now() - ts) / 1000;
    if (age <= 5) return '#4caf50';
    return '#ff9800';
}

export function cloneLayoutSlots(slots) {
    return JSON.parse(JSON.stringify(slots));
}

// 取模块 id 的参数部分（"disk-text:Macintosh HD" → "Macintosh HD"）。
// 不能用 split(':')[1]：Windows 装载点是盘符（如 "C:\"），本身含冒号。
export function moduleArg(moduleId) {
    const i = String(moduleId).indexOf(':');
    return i < 0 ? '' : String(moduleId).slice(i + 1);
}

// === 磁盘标识 ===
// 同一名称的磁盘可能对应多个装载点（macOS 的 "Macintosh HD" 同时挂载在 / 与
// /System/Volumes/Data，Windows 下则是盘符）。名称唯一时沿用纯名称（兼容已有配置），
// 重名时追加 "@装载点" 以区分。
export function diskKey(disk, disks) {
    const name = disk?.name || '';
    const dup = (disks || []).some((d) => d !== disk && d.name === name);
    return dup ? `${name}@${disk.mount_point || ''}` : name;
}

export function findDisk(disks, key) {
    const at = String(key).indexOf('@');
    if (at >= 0) {
        const name = String(key).slice(0, at);
        const mount = String(key).slice(at + 1);
        return (disks || []).find((d) => d.name === name && (d.mount_point || '') === mount) || null;
    }
    return (disks || []).find((d) => d.name === key) || null;
}
