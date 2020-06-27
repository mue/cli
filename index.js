#! /usr/bin/env node
const leeks = require('leeks.js');
const wallpaper = require('wallpaper');
const download = require('download');
const got = require('got');
const fs = require('fs');
const clipboard = require('clipboardy');
//require('console-jpeg').attachTo(console);

const args = process.argv.slice(2, 3)[0];
const arg2 = process.argv.slice(3, 4)[0].replace('--', '');

const changeWallpaper = async () => {
    if (!fs.existsSync('./images')) fs.mkdirSync('./images');
    let apidata = await got('https://api.muetab.xyz/getImage');
    apidata = JSON.parse(apidata.body);
    const imagedata = await download(apidata.file);
    fs.writeFileSync(`./images/${apidata.file.split('mue/')[1]}`, imagedata);
    wallpaper.set(`./images/${apidata.file.split('mue/')[1]}`);
}

const sendQuote = async () => {
    let apidata = await got('https://api.muetab.xyz/getQuote');
    apidata = JSON.parse(apidata.body);
    let quote = `"${apidata.quote}" - ${apidata.author}`;
    if (arg2 === 'copy') await clipboard.write(quote);
    console.log(quote);
}

const sendImage = async () => {
    if (!fs.existsSync('./images')) fs.mkdirSync('./images');
    let apidata = await got('https://api.muetab.xyz/getImage');
    apidata = JSON.parse(apidata.body);
    const imagedata = await download(apidata.file);
    fs.writeFileSync(`./images/${apidata.file.split('mue/')[1]}`, imagedata);
    //console.jpeg(fs.readFileSync(`./images/${apidata.file.split('mue/')[1]}`));
}

switch (args) {
    case 'wallpaper': {
        changeWallpaper();
        break;
    }

    case 'quote': {
        sendQuote();
        break;
    }

    case 'image': {
        sendImage();
        break;
    }

    default: {
        return console.log(`${leeks.colours.yellow('Mue CLI')} - ${leeks.colors.blue(leeks.styles.italic('Mue in the terminal!'))}
${leeks.colours.magenta('Copyright 2020 Mue (https://muetab.xyz)')}
Usage: mue [command]
     wallpaper - Change the wallpaper to a random Mue one
     quote - Sends a random Mue quote in the terminal
     image - Sends a random Mue image in the terminal
`);
    }
}