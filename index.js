const { app, BrowserWindow, Tray, Menu, shell } = require('electron');
const util = require('./util.js');

let mainWindow;

const loadWindow = () => {
  mainWindow = new BrowserWindow({
    width: 400,
    height: 600,
    frame: false,
    resizable: false,
    backgroundColor: '#FFF',
    webPreferences: {
        nodeIntegration: true
    }
});

  mainWindow.loadFile('window/index.html');
}

app.on('ready', () => {
  // Window
  loadWindow();

  // Tray
  const tray = new Tray('./assets/img/icon.png');
  tray.setToolTip('Mue');
  tray.setContextMenu(Menu.buildFromTemplate([
    { 
      label: 'Open', 
      click: () => loadWindow()
    },
    { 
      label: 'Change Wallpaper', 
      click: () => util.changeWallpaper()
    },
    { 
      type: 'separator' 
    },
    { 
      label: 'Mue Desktop', 
      click: () => shell.openExternal('https://muetab.xyz') 
    }
  ]));
});

app.on('window-all-closed', () => {
    mainWindow.close();
});