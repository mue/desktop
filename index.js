const { app, BrowserWindow, Tray, Menu } = require('electron');


app.on('ready', () => {
  // Window
  const mainWindow = new BrowserWindow({
    width: 800,
    height: 600,
    webPreferences: { 
        nodeIntegration: true 
    }
  });

  mainWindow.loadFile('window/index.html');
  // Tray
  const tray = new Tray('./assets/img/icon.png');
  tray.setToolTip('Mue')
  tray.setContextMenu(Menu.buildFromTemplate([
    { label: 'Henlo', },
    { type: 'separator' },
    { label: 'Mue Desktop' }
  ]));
});

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') app.quit();
});

app.on('activate', function () {
  if (BrowserWindow.getAllWindows().length === 0) createWindow();
});