//* Imports
const wallpaper = require('wallpaper');
const download = require('download');
const got = require('got');
const fs = require('fs');

//* Functions
// Images
module.exports.changeWallpaper = async () => {
    if (!fs.existsSync('./images')) fs.mkdirSync('./images');
    let apidata = await got('https://api.muetab.xyz/getImage');
    apidata = JSON.parse(apidata.body);
    const imagedata = await download(apidata.file)
    fs.writeFileSync(`./images/${apidata.file.split('mue/')[1]}`, imagedata);
    wallpaper.set(`./images/${apidata.file.split('mue/')[1]}`);
}

module.exports.nukeImages = () => {
    fs.unlinkSync('./images');
    fs.mkdirSync('./images');
}

module.exports.setQuote = async () => {
    let apidata = await got('https://api.muetab.xyz/getQuote');
    apidata = JSON.parse(apidata.body);
    document.getElementById('quote').textContent = `"${apidata.quote}" - ${apidata.author}`
}

module.exports.runEveryMin = () => {
    
}