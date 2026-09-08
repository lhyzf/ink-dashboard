// === 控制层渲染 ===
function renderScreenBtns() {
    var container = document.getElementById('screen-btns');
    container.innerHTML = '';
    SCREENS.forEach(function(scr, i) {
        var btn = document.createElement('button');
        btn.className = 'screen-btn' + (i === currentScreenIndex ? ' active' : '');
        btn.textContent = scr.name;
        btn.addEventListener('click', function() {
            switchScreen(i);
        });
        container.appendChild(btn);
    });
}

function renderDefaultScreenSelect() {
    var sel = document.getElementById('default-screen-select');
    sel.innerHTML = '';
    SCREENS.forEach(function(scr, i) {
        var opt = document.createElement('option');
        opt.value = scr.id;
        opt.textContent = scr.name;
        if (scr.id === settings.defaultScreen) opt.selected = true;
        sel.appendChild(opt);
    });
    sel.onchange = function() {
        settings.defaultScreen = sel.value;
        saveSettings();
    };
}

function renderAnimType() {
    var sel = document.getElementById('anim-type');
    if (!sel) return;
    sel.innerHTML = '';
    var types = [
        { value: 'stripe', label: '条纹' },
        { value: 'flicker', label: '闪烁' },
    ];
    types.forEach(function(t) {
        var opt = document.createElement('option');
        opt.value = t.value;
        opt.textContent = t.label;
        if (t.value === settings.animType) opt.selected = true;
        sel.appendChild(opt);
    });
    sel.onchange = function() {
        settings.animType = sel.value;
        saveSettings();
        renderAnimTypeUI();
    };
    renderAnimTypeUI();
}

function renderAnimTypeUI() {
    var isStripe = settings.animType === 'stripe';
    var stripeWrap = document.getElementById('anim-duration-wrap');
    var flickerWrap = document.getElementById('anim-flicker-wrap');
    if (stripeWrap) stripeWrap.style.display = isStripe ? '' : 'none';
    if (flickerWrap) flickerWrap.style.display = isStripe ? 'none' : '';

    if (isStripe) {
        var input = document.getElementById('anim-duration');
        var bwInput = document.getElementById('stripe-bar-width');
        if (input) {
            input.value = settings.animConfig.stripe.duration;
            input.onchange = function() {
                var v = parseInt(input.value, 10);
                if (v >= 100) {
                    settings.animConfig.stripe.duration = v;
                    animDuration = v;
                    saveSettings();
                }
            };
        }
        if (bwInput) {
            bwInput.value = settings.animConfig.stripe.barWidth;
            bwInput.onchange = function() {
                var v = parseInt(bwInput.value, 10);
                if (v >= 50) {
                    settings.animConfig.stripe.barWidth = v;
                    saveSettings();
                }
            };
        }
        var repInput = document.getElementById('stripe-repeats');
        if (repInput) {
            repInput.value = settings.animConfig.stripe.stripeRepeats;
            repInput.onchange = function() {
                var v = parseInt(repInput.value, 10);
                if (v >= 1) {
                    settings.animConfig.stripe.stripeRepeats = v;
                    saveSettings();
                }
            };
        }
    } else {
        var durInput = document.getElementById('flicker-duration');
        var cycInput = document.getElementById('flicker-cycles');
        if (durInput) {
            durInput.value = settings.animConfig.flicker.duration;
            durInput.onchange = function() {
                var v = parseInt(durInput.value, 10);
                if (v >= 100) {
                    settings.animConfig.flicker.duration = v;
                    saveSettings();
                }
            };
        }
        if (cycInput) {
            cycInput.value = settings.animConfig.flicker.cycles;
            cycInput.onchange = function() {
                var v = parseInt(cycInput.value, 10);
                if (v >= 1) {
                    settings.animConfig.flicker.cycles = v;
                    saveSettings();
                }
            };
        }
    }
}

function renderDisplayRatio() {
    var inputW = document.getElementById('ratio-w');
    var inputH = document.getElementById('ratio-h');
    inputW.value = settings.displayRatioW || 16;
    inputH.value = settings.displayRatioH || 9;
    var onChange = function() {
        var w = parseInt(inputW.value, 10);
        var h = parseInt(inputH.value, 10);
        if (w > 0 && h > 0) {
            settings.displayRatioW = w;
            settings.displayRatioH = h;
            saveSettings();
            applyScale();
            setTimeout(function() { reinitAllCharts(); }, 50);
        }
    };
    inputW.onchange = onChange;
    inputH.onchange = onChange;
}

function renderPeakRanges() {
    var container = document.getElementById('peak-list');
    container.innerHTML = '';
    settings.peakRanges.forEach(function(item, idx) {
        var div = document.createElement('div');
        div.className = 'peak-item';

        var startInput = document.createElement('input');
        startInput.type = 'time';
        startInput.value = item.start;
        startInput.onchange = function() {
            settings.peakRanges[idx].start = startInput.value;
            saveSettings();
        };

        var sep = document.createElement('span');
        sep.textContent = '→';
        sep.style.color = '#999';
        sep.style.fontSize = '11px';

        var endInput = document.createElement('input');
        endInput.type = 'time';
        endInput.value = item.end;
        endInput.onchange = function() {
            settings.peakRanges[idx].end = endInput.value;
            saveSettings();
        };

        var removeBtn = document.createElement('span');
        removeBtn.className = 'remove-btn';
        removeBtn.textContent = '×';
        removeBtn.addEventListener('click', function() {
            settings.peakRanges.splice(idx, 1);
            saveSettings();
            renderPeakRanges();
        });

        div.appendChild(startInput);
        div.appendChild(sep);
        div.appendChild(endInput);
        div.appendChild(removeBtn);
        container.appendChild(div);
    });
}

function populateDiskSelector(select) {
    select.innerHTML = '';
    var opt0 = document.createElement('option');
    opt0.value = '';
    opt0.textContent = '磁盘';
    select.appendChild(opt0);

    var disks = cachedDiskList || [];
    disks.forEach(function(d) {
        var opt = document.createElement('option');
        opt.value = d.name;
        opt.textContent = d.name + ' (' + fmtGB(d.total) + ' GB)';
        select.appendChild(opt);
    });
}

function populateIfaceSelector(select) {
    select.innerHTML = '';
    var opt0 = document.createElement('option');
    opt0.value = '';
    opt0.textContent = '网络接口';
    select.appendChild(opt0);

    var ifaces = ifaceList || [];
    ifaces.forEach(function(iface) {
        var opt = document.createElement('option');
        opt.value = iface.name;
        opt.textContent = iface.display + ' (' + iface.name + ')';
        select.appendChild(opt);
    });
}

function renderSlotControls() {
    for (var i = 0; i < 4; i++) {
        setupSlotControl(i);
    }
    renderLayoutState();
}

function setupSlotControl(slotIdx, _modeChanging) {
        var container = document.getElementById('slot-modules-' + slotIdx);
        var flowContainer = document.getElementById('add-module-flow-' + slotIdx);
        if (!container || !flowContainer) return;

        // Get mode from HTML-defined select (slot-1/2/3) or fixed "text" (slot-0)
        var modeSelect = document.getElementById('slot-mode-' + slotIdx);
        function getMode() {
            if (slotIdx === 0) return 'text';
            return modeSelect ? modeSelect.value : 'text';
        }

        // Sync mode select to current slot state (only on initial render, not mode change)
        if (modeSelect && !_modeChanging) {
            var currentModules = settings.panelSlots[slotIdx].modules;
            var hasChart = currentModules.length === 1 && currentModules[0].split(':')[0].endsWith('-chart');
            modeSelect.value = hasChart ? 'chart' : 'text';
        }
        // Mode change handler
        if (modeSelect && !modeSelect._bound) {
            modeSelect._bound = true;
            modeSelect.addEventListener('change', function() {
                var newMode = modeSelect.value;
                mutableLayout(); // 共享默认布局 → 派生当前源副本
                if (newMode === 'chart') {
                    settings.panelSlots[slotIdx].modules = ['cpu-chart'];
                } else {
                    settings.panelSlots[slotIdx].modules = [];
                }
                saveSettings();
                setupSlotControl(slotIdx, true);
                renderAllSlots();
            });
        }

        // Current modules list + inline item selectors
        container.innerHTML = '';
        var isChart = getMode() === 'chart';
        var ITEM_LABELS = { cpu: 'CPU', gpu: 'GPU', mem: 'MEMORY', disk: 'DISK', net: 'NETWORK' };
        var ITEMS = isChart ? CHART_ITEMS : TEXT_ITEMS;
        var suffix = isChart ? '-chart' : '-text';

        function buildModuleSelect(moduleId, modIdx) {
            var baseId = moduleId.split(':')[0];
            var item = baseId.replace(suffix, ''); // 'cpu-chart' → 'cpu'

            var sel = document.createElement('select');
            sel.className = 'slot-module-select';

            ITEMS.forEach(function(it) {
                var opt = document.createElement('option');
                opt.value = it;
                opt.textContent = ITEM_LABELS[it];
                if (it === item) opt.selected = true;
                sel.appendChild(opt);
            });

            sel.addEventListener('change', function() {
                var newItem = sel.value;
                var newId = newItem + suffix;
                // For net, need interface — use first available or existing
                if (newItem === 'net') {
                    var existing = moduleId.split(':')[1] || (ifaceList.length > 0 ? ifaceList[0].name : '');
                    if (!existing) { sel.value = item; return; }
                    newId = newItem + suffix + ':' + existing;
                }
                // For disk, need disk name — use existing or first available
                if (newItem === 'disk') {
                    var existingDisk = moduleId.split(':')[0] === 'disk-text' ? moduleId.split(':')[1] : '';
                    var disk = existingDisk || (cachedDiskList.length > 0 ? cachedDiskList[0].name : '');
                    if (!disk) { sel.value = item; return; }
                    newId = 'disk-text:' + disk;
                }
                mutableLayout(); // 共享默认布局 → 派生当前源副本
                var mods = settings.panelSlots[slotIdx].modules;
                if (isChart) {
                    mods = [newId];
                    settings.panelSlots[slotIdx].modules = mods;
                } else {
                    mods[modIdx] = newId;
                }
                saveSettings();
                renderAllSlots();
                setupSlotControl(slotIdx, true);
            });

            // For net modules, show sub-select for interface
            if (item === 'net') {
                var ifaceSel = document.createElement('select');
                ifaceSel.className = 'slot-module-select';
                var currentIface = moduleId.split(':')[1] || firstActiveIface();
                (ifaceList || []).forEach(function(ifc) {
                    var opt = document.createElement('option');
                    opt.value = ifc.name;
                    opt.textContent = ifc.display + ' (' + ifc.name + ')';
                    if (ifc.name === currentIface) opt.selected = true;
                    ifaceSel.appendChild(opt);
                });
                var ifaceFound = (ifaceList || []).some(function(ifc) { return ifc.name === currentIface; });
                if (currentIface && !ifaceFound) {
                    var missOpt = document.createElement('option');
                    missOpt.value = '';
                    missOpt.disabled = true;
                    missOpt.textContent = currentIface + ' (该设备不可用)';
                    ifaceSel.appendChild(missOpt);
                }
                ifaceSel.addEventListener('change', function() {
                    mutableLayout(); // 共享默认布局 → 派生当前源副本
                    var mods = settings.panelSlots[slotIdx].modules;
                    var newId = item + suffix + ':' + ifaceSel.value;
                    if (isChart) {
                        settings.panelSlots[slotIdx].modules = [newId];
                    } else {
                        mods[modIdx] = newId;
                    }
                    saveSettings();
                    renderAllSlots();
                    setupSlotControl(slotIdx, true);
                });
                var wrap = document.createElement('div');
                wrap.className = 'slot-module-item';
                wrap.appendChild(sel);
                wrap.appendChild(ifaceSel);
                if (!isChart) {
                    var spacer = document.createElement('span');
                    spacer.style.flex = '1';
                    wrap.appendChild(spacer);
                    wrap.appendChild(buildRemoveBtn(slotIdx, moduleId));
                }
                return wrap;
            }

            // For disk modules (text mode), show sub-select for disk name
            if (item === 'disk' && !isChart) {
                var diskSel = document.createElement('select');
                diskSel.className = 'slot-module-select';
                var currentDisk = moduleId.split(':')[1] || '';
                var disks = cachedDiskList || [];
                // Deduplicate by name
                var seen = {};
                var uniqueDisks = [];
                disks.forEach(function(d) {
                    if (!seen[d.name]) { seen[d.name] = true; uniqueDisks.push(d); }
                });
                if (uniqueDisks.length === 0) {
                    var opt = document.createElement('option');
                    opt.value = '';
                    opt.textContent = currentDisk || '等待数据...';
                    opt.disabled = true;
                    diskSel.appendChild(opt);
                }
                uniqueDisks.forEach(function(d) {
                    var opt = document.createElement('option');
                    opt.value = d.name;
                    opt.textContent = d.name;
                    if (d.name === currentDisk) opt.selected = true;
                    diskSel.appendChild(opt);
                });
                var diskFound = uniqueDisks.some(function(d) { return d.name === currentDisk; });
                if (currentDisk && !diskFound) {
                    var missOpt = document.createElement('option');
                    missOpt.value = '';
                    missOpt.disabled = true;
                    missOpt.textContent = currentDisk + ' (该设备不可用)';
                    diskSel.appendChild(missOpt);
                }
                diskSel.addEventListener('change', function() {
                    if (!diskSel.value) return;
                    mutableLayout(); // 共享默认布局 → 派生当前源副本
                    var mods = settings.panelSlots[slotIdx].modules;
                    mods[modIdx] = 'disk-text:' + diskSel.value;
                    saveSettings();
                    renderAllSlots();
                    setupSlotControl(slotIdx, true);
                });
                var wrap = document.createElement('div');
                wrap.className = 'slot-module-item';
                wrap.appendChild(sel);
                wrap.appendChild(diskSel);
                var spacer = document.createElement('span');
                spacer.style.flex = '1';
                wrap.appendChild(spacer);
                wrap.appendChild(buildRemoveBtn(slotIdx, moduleId));
                return wrap;
            }

            var wrap = document.createElement('div');
            wrap.className = 'slot-module-item';
            wrap.appendChild(sel);
            if (!isChart) {
                var spacer = document.createElement('span');
                spacer.style.flex = '1';
                wrap.appendChild(spacer);
                wrap.appendChild(buildRemoveBtn(slotIdx, moduleId));
            }
            return wrap;
        }

        function buildRemoveBtn(sid, modId) {
            var btn = document.createElement('span');
            btn.className = 'remove-btn';
            btn.textContent = '×';
            btn.addEventListener('click', function() { removeModuleFromSlot(sid, modId); });
            return btn;
        }

        settings.panelSlots[slotIdx].modules.forEach(function(moduleId, modIdx) {
            var el = buildModuleSelect(moduleId, modIdx);
            // Drag support for text mode
            if (!isChart) {
                el.style.cursor = 'grab';
                el.addEventListener('pointerdown', function(e) {
                    if (e.target.tagName === 'SELECT') return;
                    e.preventDefault();
                    var startY = e.clientY;
                    var dragged = false;
                    var clone = null;
                    var origIdx = modIdx;

                    function onMove(ev) {
                        var dy = ev.clientY - startY;
                        if (!dragged && Math.abs(dy) < 5) return;
                        if (!dragged) {
                            dragged = true;
                            el.style.opacity = '0.3';
                            clone = el.cloneNode(true);
                            clone.style.position = 'fixed';
                            clone.style.width = el.offsetWidth + 'px';
                            clone.style.opacity = '0.8';
                            clone.style.pointerEvents = 'none';
                            clone.style.zIndex = '10000';
                            document.body.appendChild(clone);
                        }
                        if (clone) {
                            clone.style.left = (ev.clientX - el.offsetWidth / 2) + 'px';
                            clone.style.top = (ev.clientY - 10) + 'px';
                        }
                        var items = container.querySelectorAll('.slot-module-item');
                        items.forEach(function(el2) { el2.style.borderTop = ''; el2.style.borderBottom = ''; });
                        var target = document.elementFromPoint(ev.clientX, ev.clientY);
                        if (target && target.classList.contains('slot-module-item') && target !== el) {
                            var rect = target.getBoundingClientRect();
                            if (ev.clientY < rect.top + rect.height / 2) {
                                target.style.borderTop = '2px solid #888';
                            } else {
                                target.style.borderBottom = '2px solid #888';
                            }
                        }
                    }

                    function onUp(ev) {
                        document.removeEventListener('pointermove', onMove);
                        document.removeEventListener('pointerup', onUp);
                        if (clone) { document.body.removeChild(clone); }
                        el.style.opacity = '';
                        if (!dragged) return;
                        var items = container.querySelectorAll('.slot-module-item');
                        items.forEach(function(el2) { el2.style.borderTop = ''; el2.style.borderBottom = ''; });
                        var target = document.elementFromPoint(ev.clientX, ev.clientY);
                        if (!target) return;
                        while (target && !target.classList.contains('slot-module-item') && target !== container) {
                            target = target.parentElement;
                        }
                        if (!target || target === el || !target.classList.contains('slot-module-item')) return;
                        var allItems = Array.from(container.querySelectorAll('.slot-module-item'));
                        var toIdx = allItems.indexOf(target);
                        if (toIdx < 0) return;
                        var rect = target.getBoundingClientRect();
                        if (ev.clientY >= rect.top + rect.height / 2) toIdx += 1;
                        mutableLayout(); // 共享默认布局 → 派生当前源副本
                        var mods = settings.panelSlots[slotIdx].modules;
                        var moved = mods.splice(origIdx, 1)[0];
                        if (toIdx > origIdx) toIdx--;
                        mods.splice(toIdx, 0, moved);
                        saveSettings();
                        renderAllSlots();
                        setupSlotControl(slotIdx, true);
                    }
                    document.addEventListener('pointermove', onMove);
                    document.addEventListener('pointerup', onUp);
                });
            }
            container.appendChild(el);
        });

        // Add button for text mode
        flowContainer.innerHTML = '';
        if (!isChart) {
            var addBtn = document.createElement('button');
            addBtn.className = 'ctrl-btn slot-add-btn';
            addBtn.textContent = '+';
            flowContainer.appendChild(addBtn);

            addBtn.addEventListener('click', function() {
                var existing = settings.panelSlots[slotIdx].modules.map(function(m) { return m.split(':')[0]; });
                var newItem = null;
                TEXT_ITEMS.forEach(function(it) {
                    if (!newItem && existing.indexOf(it + '-text') < 0) newItem = it;
                });
                if (!newItem) return;
                var moduleId = newItem + '-text';
                if (newItem === 'net') {
                    var iface = ifaceList.length > 0 ? ifaceList[0].name : '';
                    if (!iface) return;
                    moduleId = 'net-text:' + iface;
                } else if (newItem === 'disk') {
                    var disk = cachedDiskList.length > 0 ? cachedDiskList[0].name : '';
                    if (!disk) return;
                    moduleId = 'disk-text:' + disk;
                }
                addModuleToSlot(slotIdx, moduleId);
                setupSlotControl(slotIdx, true);
            });
        }
        renderLayoutState();
}

function updateControlUI() {
    renderScreenBtns();
    renderDefaultScreenSelect();
    renderAnimType();
    renderDisplayRatio();
    renderPeakRanges();
    renderScheduleList();
    renderSlotControls();
}

// === 每源布局状态（面板布局区顶行） ===
function renderLayoutState() {
    var row = document.getElementById('layout-state-row');
    if (!row) return;
    row.innerHTML = '';
    var r = resolvedLayout(activeSourceId);

    var txt = document.createElement('span');
    txt.className = 'layout-state-text';
    if (r.shared) {
        txt.textContent = '布局：所有源共享默认模板（改动会先作用于当前源）';
    } else {
        txt.textContent = '布局：当前源 "' + activeSourceName + '" 独立（与其他源互不影响）';
    }
    row.appendChild(txt);

    if (!r.shared) {
        var btnShare = document.createElement('button');
        btnShare.className = 'ctrl-btn layout-state-btn';
        btnShare.textContent = '设为所有源默认';
        btnShare.title = '复制当前源布局为共享默认模板，供其余未定制源回退使用';
        btnShare.addEventListener('click', function() { shareActiveLayoutToAll(); });
        row.appendChild(btnShare);

        var btnReset = document.createElement('button');
        btnReset.className = 'ctrl-btn layout-state-btn';
        btnReset.textContent = '恢复默认';
        btnReset.title = '删除当前源的定制，回退到共享默认模板';
        btnReset.addEventListener('click', function() { resetActiveLayoutToDefault(); });
        row.appendChild(btnReset);
    }
}

function shareActiveLayoutToAll() {
    var r = resolvedLayout(activeSourceId);
    if (r.shared) return;
    if (!settings.layouts) settings.layouts = {};
    settings.layouts[LAYOUT_DEFAULT_KEY] = { slots: cloneLayoutSlots(r.slots) };
    delete settings.layouts[activeSourceId];
    syncPanelSlotsAlias();
    saveSettings();
    renderAllSlots();
    renderSlotControls();
}

function resetActiveLayoutToDefault() {
    if (!settings.layouts) settings.layouts = {};
    delete settings.layouts[activeSourceId];
    syncPanelSlotsAlias();
    saveSettings();
    renderAllSlots();
    renderSlotControls();
}

// === 定时切换（时间段制） ===
function parseTime(str) {
    var parts = str.split(':').map(Number);
    return { h: parts[0] || 0, m: parts[1] || 0 };
}

function timeToMinutes(t) {
    return t.h * 60 + t.m;
}

function isTimeInRange(now, start, end) {
    var nowMin = now.h * 60 + now.m;
    var startMin = timeToMinutes(start);
    var endMin = timeToMinutes(end);

    if (startMin <= endMin) {
        return nowMin >= startMin && nowMin < endMin;
    } else {
        return nowMin >= startMin || nowMin < endMin;
    }
}

function getScreenForCurrentTime() {
    if (!settings.scheduleEnabled || settings.schedule.length === 0) {
        return settings.defaultScreen;
    }
    var now = new Date();
    var nowTime = { h: now.getHours(), m: now.getMinutes() };

    for (var j = 0; j < settings.schedule.length; j++) {
        var item = settings.schedule[j];
        if (isTimeInRange(nowTime, parseTime(item.start), parseTime(item.end))) {
            return item.screen;
        }
    }
    return settings.defaultScreen;
}

var scheduleCheckTimer = null;
var lastScheduleMinute = -1;

function startScheduleChecker() {
    if (scheduleCheckTimer) {
        clearInterval(scheduleCheckTimer);
        scheduleCheckTimer = null;
    }
    lastScheduleMinute = -1;
    if (!settings.scheduleEnabled || settings.schedule.length === 0) return;

    scheduleCheckTimer = setInterval(function() {
        var now = new Date();
        var currentMinute = now.getHours() * 60 + now.getMinutes();
        if (currentMinute !== lastScheduleMinute) {
            lastScheduleMinute = currentMinute;
            checkAndSwitchBySchedule();
        }
    }, 1000);

    checkAndSwitchBySchedule();
}

function checkAndSwitchBySchedule() {
    var targetScreenId = getScreenForCurrentTime();
    var targetIdx = SCREENS.findIndex(function(s) { return s.id === targetScreenId; });
    if (targetIdx >= 0 && targetIdx !== currentScreenIndex && !isTransitioning) {
        switchScreen(targetIdx);
    }
}

function renderScheduleList() {
    var container = document.getElementById('schedule-list');
    container.innerHTML = '';
    settings.schedule.forEach(function(item, idx) {
        var div = document.createElement('div');
        div.className = 'schedule-item';

        var sel = document.createElement('select');
        SCREENS.forEach(function(scr) {
            var opt = document.createElement('option');
            opt.value = scr.id;
            opt.textContent = scr.name;
            if (scr.id === item.screen) opt.selected = true;
            sel.appendChild(opt);
        });
        sel.onchange = function() {
            settings.schedule[idx].screen = sel.value;
            saveSettings();
            startScheduleChecker();
        };

        var startInput = document.createElement('input');
        startInput.type = 'time';
        startInput.value = item.start;
        startInput.title = '开始时间';
        startInput.onchange = function() {
            settings.schedule[idx].start = startInput.value;
            saveSettings();
            startScheduleChecker();
        };

        var sep = document.createElement('span');
        sep.textContent = '→';
        sep.style.color = '#999';
        sep.style.fontSize = '11px';

        var endInput = document.createElement('input');
        endInput.type = 'time';
        endInput.value = item.end;
        endInput.title = '结束时间';
        endInput.onchange = function() {
            settings.schedule[idx].end = endInput.value;
            saveSettings();
            startScheduleChecker();
        };

        var removeBtn = document.createElement('span');
        removeBtn.className = 'remove-btn';
        removeBtn.textContent = '×';
        removeBtn.addEventListener('click', function() {
            settings.schedule.splice(idx, 1);
            saveSettings();
            renderScheduleList();
            startScheduleChecker();
        });

        div.appendChild(sel);
        div.appendChild(startInput);
        div.appendChild(sep);
        div.appendChild(endInput);
        div.appendChild(removeBtn);
        container.appendChild(div);
    });

    var checkbox = document.getElementById('schedule-enabled');
    checkbox.checked = settings.scheduleEnabled;
    checkbox.onchange = function() {
        settings.scheduleEnabled = checkbox.checked;
        saveSettings();
        startScheduleChecker();
    };
}

document.getElementById('add-schedule-btn').addEventListener('click', function() {
    settings.schedule.push({
        screen: SCREENS[1].id,
        start: '22:00',
        end: '08:00'
    });
    saveSettings();
    renderScheduleList();
    startScheduleChecker();
});

document.getElementById('add-peak-btn').addEventListener('click', function() {
    settings.peakRanges.push({ start: '09:00', end: '12:00' });
    saveSettings();
    renderPeakRanges();
});
