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
}

function setupSlotControl(slotIdx) {
        var container = document.getElementById('slot-modules-' + slotIdx);
        var flowContainer = document.getElementById('add-module-flow-' + slotIdx);
        if (!container || !flowContainer) return;

        // Get mode from HTML-defined select (slot-1/2/3) or fixed "text" (slot-0)
        var modeSelect = document.getElementById('slot-mode-' + slotIdx);
        function getMode() {
            if (slotIdx === 0) return 'text';
            return modeSelect ? modeSelect.value : 'text';
        }

        // Sync mode select to current slot state
        if (modeSelect) {
            var currentModules = settings.panelSlots[slotIdx].modules;
            var hasChart = currentModules.length === 1 && currentModules[0].split(':')[0].endsWith('-chart');
            modeSelect.value = hasChart ? 'chart' : 'text';
            // Mode change: clear slot and rebuild
            modeSelect.onchange = function() {
                settings.panelSlots[slotIdx].modules = [];
                saveSettings();
                setupSlotControl(slotIdx);
                renderAllSlots();
            };
        }

        // Current modules list
        container.innerHTML = '';
        var isTextMode = getMode() === 'text';
        settings.panelSlots[slotIdx].modules.forEach(function(moduleId, modIdx) {
            var baseId = moduleId.split(':')[0];
            var def = MODULE_DEFS[baseId];
            var item = document.createElement('div');
            item.className = 'slot-module-item';

            // Text label (flex:1 pushes remove btn to right)
            var label = document.createElement('span');
            label.className = 'slot-module-label';
            label.textContent = def ? def.title : moduleId;
            if (moduleId.includes(':')) {
                label.textContent += ':' + moduleId.split(':')[1];
            }
            item.appendChild(label);

            // Remove button (fixed right)
            var removeBtn = document.createElement('span');
            removeBtn.className = 'remove-btn';
            removeBtn.textContent = '×';
            (function(sid, modId) {
                removeBtn.addEventListener('click', function() { removeModuleFromSlot(sid, modId); });
            })(slotIdx, moduleId);
            item.appendChild(removeBtn);

            // Drag support for text mode (pointer events for reliability)
            if (isTextMode) {
                item.style.cursor = 'grab';
                item.addEventListener('pointerdown', function(e) {
                    if (e.target.classList.contains('remove-btn')) return;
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
                            item.style.opacity = '0.3';
                            clone = item.cloneNode(true);
                            clone.style.position = 'fixed';
                            clone.style.width = item.offsetWidth + 'px';
                            clone.style.opacity = '0.8';
                            clone.style.pointerEvents = 'none';
                            clone.style.zIndex = '10000';
                            document.body.appendChild(clone);
                        }
                        if (clone) {
                            clone.style.left = (ev.clientX - item.offsetWidth / 2) + 'px';
                            clone.style.top = (ev.clientY - 10) + 'px';
                        }
                        // Highlight drop target (top/bottom half determines insert position)
                        var items = container.querySelectorAll('.slot-module-item');
                        items.forEach(function(el) { el.style.borderTop = ''; el.style.borderBottom = ''; });
                        var target = document.elementFromPoint(ev.clientX, ev.clientY);
                        if (target && target.classList.contains('slot-module-item') && target !== item) {
                            var rect = target.getBoundingClientRect();
                            var inTopHalf = ev.clientY < rect.top + rect.height / 2;
                            if (inTopHalf) {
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
                        item.style.opacity = '';
                        if (!dragged) return;

                        // Find drop target
                        var items = container.querySelectorAll('.slot-module-item');
                        items.forEach(function(el) { el.style.borderTop = ''; el.style.borderBottom = ''; });
                        var target = document.elementFromPoint(ev.clientX, ev.clientY);
                        if (!target) return;
                        // Walk up to find .slot-module-item
                        while (target && !target.classList.contains('slot-module-item') && target !== container) {
                            target = target.parentElement;
                        }
                        if (!target || target === item || !target.classList.contains('slot-module-item')) return;

                        // Find target index
                        var allItems = Array.from(container.querySelectorAll('.slot-module-item'));
                        var toIdx = allItems.indexOf(target);
                        if (toIdx < 0) return;

                        // If pointer is in bottom half, insert AFTER target
                        var rect = target.getBoundingClientRect();
                        if (ev.clientY >= rect.top + rect.height / 2) {
                            toIdx += 1;
                        }

                        var mods = settings.panelSlots[slotIdx].modules;
                        var moved = mods.splice(origIdx, 1)[0];
                        if (toIdx > origIdx) toIdx--; // adjust for removed element
                        mods.splice(toIdx, 0, moved);
                        saveSettings();
                        renderAllSlots();
                        renderSlotControls();
                    }

                    document.addEventListener('pointermove', onMove);
                    document.addEventListener('pointerup', onUp);
                });
            }

            container.appendChild(item);
        });

        // Add module flow (no mode select — it's in the header)
        flowContainer.innerHTML = '';

        var ITEM_LABELS = { cpu: 'CPU', gpu: 'GPU', mem: 'MEMORY', disk: 'DISK', net: 'NETWORK' };
        var isChart = getMode() === 'chart';

        if (isChart) {
            // Chart mode: item select directly applies, no button needed
            var itemSelect = document.createElement('select');
            itemSelect.className = 'slot-item-select';
            flowContainer.appendChild(itemSelect);

            var subSelect = document.createElement('select');
            subSelect.className = 'slot-sub-select';
            subSelect.style.display = 'none';
            flowContainer.appendChild(subSelect);

            // Default to current chart item
            var currentModule = settings.panelSlots[slotIdx].modules[0] || '';
            var currentItem = currentModule.split('-')[0]; // 'cpu-chart' → 'cpu'

            CHART_ITEMS.forEach(function(it) {
                var opt = document.createElement('option');
                opt.value = it;
                opt.textContent = ITEM_LABELS[it];
                if (it === currentItem) opt.selected = true;
                itemSelect.appendChild(opt);
            });

            function applyChart() {
                var it = itemSelect.value;
                if (!it) return;
                if (it === 'net') {
                    var ifaceName = subSelect.value;
                    if (!ifaceName) return;
                    addModuleToSlot(slotIdx, 'net-chart:' + ifaceName);
                } else {
                    addModuleToSlot(slotIdx, it + '-chart');
                }
            }

            itemSelect.onchange = function() {
                subSelect.style.display = 'none';
                if (itemSelect.value === 'net') {
                    subSelect.style.display = '';
                    populateIfaceSelector(subSelect);
                } else {
                    applyChart();
                }
            };
            subSelect.onchange = function() { applyChart(); };

            // Show sub-select if net is already selected
            if (currentItem === 'net') {
                subSelect.style.display = '';
                populateIfaceSelector(subSelect);
            }

        } else {
            // Text mode: item select + add button
            var itemSelect = document.createElement('select');
            itemSelect.className = 'slot-item-select';
            flowContainer.appendChild(itemSelect);

            var subSelect = document.createElement('select');
            subSelect.className = 'slot-sub-select';
            subSelect.style.display = 'none';
            flowContainer.appendChild(subSelect);

            var addBtn = document.createElement('button');
            addBtn.className = 'ctrl-btn slot-add-btn';
            addBtn.textContent = '添加';
            flowContainer.appendChild(addBtn);

            function getExistingItems() {
                return settings.panelSlots[slotIdx].modules.map(function(m) {
                    return m.split(':')[0]; // 'disk-text:Mac' → 'disk-text'
                });
            }

            function populateTextItems() {
                itemSelect.innerHTML = '';
                var existing = getExistingItems();
                var firstAvailable = null;
                TEXT_ITEMS.forEach(function(it) {
                    var moduleId = it + '-text';
                    var alreadyHas = existing.indexOf(moduleId) >= 0;
                    var opt = document.createElement('option');
                    opt.value = it;
                    opt.textContent = ITEM_LABELS[it];
                    if (alreadyHas) {
                        opt.style.color = '#ccc';
                    }
                    if (!firstAvailable && !alreadyHas) {
                        firstAvailable = it;
                        opt.selected = true;
                    }
                    itemSelect.appendChild(opt);
                });
                if (!firstAvailable && TEXT_ITEMS.length > 0) {
                    itemSelect.selectedIndex = 0;
                }
                subSelect.style.display = 'none';
                // Trigger sub-select if first available is disk/net
                if (firstAvailable === 'disk') {
                    subSelect.style.display = '';
                    populateDiskSelector(subSelect);
                } else if (firstAvailable === 'net') {
                    subSelect.style.display = '';
                    populateIfaceSelector(subSelect);
                }
            }
            populateTextItems();

            itemSelect.onchange = function() {
                subSelect.style.display = 'none';
                if (itemSelect.value === 'disk') {
                    subSelect.style.display = '';
                    populateDiskSelector(subSelect);
                } else if (itemSelect.value === 'net') {
                    subSelect.style.display = '';
                    populateIfaceSelector(subSelect);
                }
            };

            addBtn.addEventListener('click', function() {
                var it = itemSelect.value;
                if (!it) return;
                var moduleId;
                if (it === 'disk') {
                    var diskName = subSelect.value;
                    if (!diskName) return;
                    moduleId = 'disk-text:' + diskName;
                } else if (it === 'net') {
                    var ifaceName = subSelect.value;
                    if (!ifaceName) return;
                    moduleId = 'net-text:' + ifaceName;
                } else {
                    moduleId = it + '-text';
                }
                addModuleToSlot(slotIdx, moduleId);
                populateTextItems();
            });
        }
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
