//* Imports
const wallpaper = require('wallpaper');
const fetch = require('node-fetch');
const fs = require('fs');

//* Internal Functions
const downloadFile = (async (url, path) => { // Based on https://stackoverflow.com/a/51302466
    const res = await fetch(url);
    const fileStream = fs.createWriteStream(path);
    await new Promise((resolve, reject) => {
        res.body.pipe(fileStream);
        res.body.on('error', (err) => reject(err));
        fileStream.on('finish', () => resolve());
    });
});

//* Exported Functions
// Images
module.exports.changeWallpaper = async () => {
    if (!fs.existsSync('./images')) fs.mkdirSync('./images');
    let apidata = await fetch('https://api.muetab.xyz/getImage');
    apidata = await apidata.json();
    const filename = apidata.file.split('mue/')[1];
    await downloadFile(apidata.file, `./images/${filename}`);
    wallpaper.set(`./images/${filename}`);
}

module.exports.nukeImages = () => {
    fs.unlinkSync('./images');
    fs.mkdirSync('./images');
}

module.exports.setQuote = async () => {
    let apidata = await fetch('https://api.muetab.xyz/getQuote');
    apidata = await apidata.json();
    document.getElementById('quote').textContent = `"${apidata.quote}"- ${apidata.author}`;
}

module.exports.runEveryMin = () => {

}