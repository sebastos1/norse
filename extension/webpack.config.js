const path = require('path');

module.exports = {
    target: 'node',
    mode: 'none',
    entry: './client.ts',
    output: {
        path: path.resolve(__dirname),
        filename: 'client.js',
        libraryTarget: 'commonjs2'
    },
    externals: {
        vscode: 'commonjs vscode'
    },
    resolve: {
        extensions: ['.ts', '.js']
    },
    module: {
        rules: [
            {
                test: /\.ts$/,
                exclude: /node_modules/,
                use: 'ts-loader'
            }
        ]
    }
};