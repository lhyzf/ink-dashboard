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

function renderSlotControls() {
    for (var i = 0; i < 4; i++) {
        var container = document.getElementById('slot-modules-' + i);
        var flowContainer = document.getElementById('add-module-flow-' + i);
        if (!container || !flowContainer) continue;

        container.innerHTML = '';
        settings.panelSlots[i].modules.forEach(function(moduleId) {
            var baseId = moduleId.split(':')[0];
            var def = MODULE_DEFS[baseId];
            var item = document.createElement('div');
            item.className = 'slot-module-item';
            item.textContent = def ? def.title : moduleId;
            if (moduleId.includes(':')) {
                item.textContent += ':' + moduleId.split(':')[1];
            }

            var removeBtn = document.createElement('span');
            removeBtn.className = 'remove-btn';
            removeBtn.textContent = '×';
            (function(slotIdx, modId) {
                removeBtn.addEventListener('click', function() { removeModuleFromSlot(slotIdx, modId); });
            })(i, moduleId);
            item.appendChild(removeBtn);
            container.appendChild(item);
        });

        flowContainer.innerHTML = '';

        var typeSelect = document.createElement('select');
        var optType0 = document.createElement('option');
        optType0.value = '';
        optType0.textContent = '显示类型';
        typeSelect.appendChild(optType0);

        if (i !== 0) {
            var optChart = document.createElement('option');
            optChart.value = 'chart';
            optChart.textContent = '图表';
            typeSelect.appendChild(optChart);
        }
        var optText = document.createElement('option');
        optText.value = 'text';
        optText.textContent = '文字';
        typeSelect.appendChild(optText);
        flowContainer.appendChild(typeSelect);

        var itemSelect = document.createElement('select');
        itemSelect.style.display = 'none';
        var optItem0 = document.createElement('option');
        optItem0.value = '';
        optItem0.textContent = '监控项';
        itemSelect.appendChild(optItem0);
        flowContainer.appendChild(itemSelect);

        var diskSelect = document.createElement('select');
        diskSelect.style.display = 'none';
        var optDisk0 = document.createElement('option');
        optDisk0.value = '';
        optDisk0.textContent = '磁盘';
        diskSelect.appendChild(optDisk0);
        flowContainer.appendChild(diskSelect);

        var addBtn = document.createElement('button');
        addBtn.textContent = '+ 添加';
        addBtn.style.display = 'none';
        flowContainer.appendChild(addBtn);

        var slotIdx = i; // capture for closures

        typeSelect.onchange = function() {
            itemSelect.innerHTML = '';
            var opt0 = document.createElement('option');
            opt0.value = '';
            opt0.textContent = '监控项';
            itemSelect.appendChild(opt0);

            diskSelect.style.display = 'none';
            addBtn.style.display = 'none';

            if (!typeSelect.value) {
                itemSelect.style.display = 'none';
                return;
            }

            itemSelect.style.display = '';
            var items = typeSelect.value === 'chart' ? CHART_ITEMS : TEXT_ITEMS;
            var ITEM_LABELS = { cpu: 'CPU', gpu: 'GPU', mem: 'MEMORY', disk: 'DISK', net: 'NETWORK' };
            items.forEach(function(item) {
                var opt = document.createElement('option');
                opt.value = item;
                opt.textContent = ITEM_LABELS[item];
                itemSelect.appendChild(opt);
            });
        };

        itemSelect.onchange = function() {
            diskSelect.style.display = 'none';
            addBtn.style.display = 'none';

            if (!itemSelect.value) return;

            if (typeSelect.value === 'text' && itemSelect.value === 'disk') {
                diskSelect.style.display = '';
                populateDiskSelector(diskSelect);
                addBtn.style.display = 'none';
            } else {
                addBtn.style.display = '';
            }
        };

        diskSelect.onchange = function() {
            if (diskSelect.value) {
                addBtn.style.display = '';
            } else {
                addBtn.style.display = 'none';
            }
        };

        addBtn.addEventListener('click', function() {
            var displayType = typeSelect.value;
            var item = itemSelect.value;
            if (!displayType || !item) return;

            var moduleId;
            if (item === 'disk' && displayType === 'text') {
                var diskName = diskSelect.value;
                if (!diskName) return;
                moduleId = 'disk-text:' + diskName;
            } else {
                moduleId = item + '-' + displayType;
            }

            addModuleToSlot(slotIdx, moduleId);

            typeSelect.value = '';
            itemSelect.style.display = 'none';
            diskSelect.style.display = 'none';
            addBtn.style.display = 'none';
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
